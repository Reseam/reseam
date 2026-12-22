// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Where a function's jumps lead: elsewhere in it, or out of it for good.

use super::{Path, Walk};
use crate::a64::walk::calls::Overrun;
use crate::a64::walk::value::Value;

impl Walk<'_> {
    /// Settles whether code that only jumps lead to, each where the function could leave, is a
    /// part of the function. It is when the function has code after it, or when it branches back
    /// into the function's range. It is another function when it starts with a landing pad, or
    /// when code between the two belongs to neither. Otherwise nothing tells, and it stays out of
    /// both.
    pub(super) fn decide(&mut self, target: u64, path: Path) {
        if self.walked.end() > target {
            self.pending.insert(target, path);
            return;
        }
        let mut ahead = Walk::new(
            self.surroundings,
            target..self.range.end,
            self.final_calls,
            Path {
                registers: path.registers.clone(),
                call: None,
            },
        );
        let coherent = ahead.everything().is_ok();
        let inside = self.range.start + 4..target;
        let mut ahead = ahead.walked;
        if ahead.branches.iter().any(|branch| inside.contains(branch)) {
            self.pending.insert(target, path);
            return;
        }
        let apart = coherent && !ahead.left_for.iter().any(|other| inside.contains(other));
        if apart && (self.surroundings.starts_function(target) || self.follows_gap(target, &path)) {
            self.walked.functions.push(target);
            self.walked.left_for.push(target);
        } else {
            self.walked.returns = true;
            self.lost = true;
        }
        ahead.functions.retain(|other| !inside.contains(other));
        self.walked.functions.append(&mut ahead.functions);
        self.walked.pointers.append(&mut ahead.pointers);
    }

    /// Whether the function's code ends before `target`: it has no frame left there, and code in
    /// between is not its own.
    fn follows_gap(&self, target: u64, path: &Path) -> bool {
        if self.lost || path.registers.has_frame() {
            return false;
        }
        let mut at = self.range.start;
        for (&start, &end) in self.walked.stretches.range(..target) {
            if self.surroundings.holds_code(at..start) {
                return true;
            }
            at = end;
        }
        self.surroundings.holds_code(at..target)
    }

    /// Follows a branch that stays in the function.
    pub(super) fn inner(&mut self, target: u64, path: Path) {
        self.walked.branches.push(target);
        if self.range.contains(&target) && !self.walked.holds(target) {
            self.pending.entry(target).or_insert(path);
        }
    }

    /// Follows a jump to the address a register holds. A function that still has a frame jumps
    /// only to its own labels, and it never loads those from an object as it does a function's
    /// address.
    pub(super) fn jump_to(&mut self, value: Value, path: &Path) -> Result<(), Overrun> {
        let targets = match value {
            Value::Address(label) => {
                self.walked.labels.push(label);
                self.walked.fragment |= !self.range.contains(&label);
                self.inner(label, path.clone());
                return Ok(());
            }
            Value::Table(table) => table.targets(self.surroundings.image),
            _ if self.is_endless(value) => return Ok(()),
            _ => None,
        };
        let in_range = |targets: &Vec<u64>| targets.iter().all(|at| self.range.contains(at));
        if let Some(targets) = targets.filter(in_range) {
            for target in targets {
                self.inner(target, path.clone());
            }
            return Ok(());
        }
        self.walked.returns = true;
        self.lost = true;
        if !path.registers.can_leave() {
            if let (Value::Loaded(_), Some(call)) = (value, path.call) {
                return Err(self.calls.overrun(call));
            }
            self.walked.incomplete = true;
        }
        Ok(())
    }

    /// Follows an unconditional branch. One out of the function's range goes to another function,
    /// which has to take down the frame when there is one.
    pub(super) fn jump(&mut self, pc: u64, target: u64, path: &Path) -> Result<(), Overrun> {
        if !self.range.contains(&target) {
            let registers = &path.registers;
            if registers.has_frame() && !self.surroundings.ends_frame(target, registers.clone()) {
                self.walked.returns = true;
                return self
                    .calls
                    .overrun_at(path.registers.stack(), path.call)
                    .map_or(Ok(()), Err);
            }
            self.walked.functions.push(target);
            self.walked.left_for.push(target);
        } else if !path.registers.can_leave() {
            self.inner(target, path.clone());
        } else if target <= pc || self.pending.contains_key(&target) {
            if !self.walked.holds(target) {
                self.pending.entry(target).or_insert_with(|| path.clone());
            }
        } else {
            self.undecided.entry(target).or_insert_with(|| path.clone());
        }
        Ok(())
    }
}
