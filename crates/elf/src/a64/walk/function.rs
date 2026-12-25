// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Following one function's code from its entry.
//!
//! A function's code is contiguous, so it lies between its entry and the next known one. Within
//! that range the walk takes only what execution reaches, and what the stack pointer and the link
//! register hold tells a jump inside the function from one that leaves it.

mod jumps;

use std::collections::BTreeMap;
use std::ops::Range;

use rustc_hash::FxHashSet;

use super::calls::{Calls, Overrun};
use super::flow::{Flow, flow};
use super::registers::{LINK, Registers};
use super::surroundings::{Surroundings, enters_function};
use super::value::{Computed, Value};
use super::walked::Walked;
use crate::a64::NOP;

/// What a path through the function holds.
#[derive(Clone)]
struct Path {
    registers: Registers,
    /// The last call on the path.
    call: Option<usize>,
}

/// The walk of one function. `jumps` settles where its jumps lead.
struct Walk<'a> {
    surroundings: Surroundings<'a>,
    range: Range<u64>,
    /// Calls found to never return, by the address after them.
    final_calls: &'a FxHashSet<u64>,
    calls: Calls,
    pending: BTreeMap<u64, Path>,
    /// Where jumps lead that may stay in the function or leave it for another one.
    undecided: BTreeMap<u64, Path>,
    /// Whether some jump leads where the walk cannot tell, so code it did not reach may still be
    /// the function's.
    lost: bool,
    walked: Walked,
}

/// Walks the function at `range.start`, whose code ends before `range.end`.
pub(super) fn walk(surroundings: Surroundings<'_>, range: Range<u64>) -> Walked {
    let mut final_calls = FxHashSet::default();
    loop {
        let path = Path {
            registers: Registers::entered(),
            call: None,
        };
        let mut walk = Walk::new(surroundings, range.clone(), &final_calls, path);
        match walk.function() {
            Ok(()) => return walk.walked,
            Err(Overrun(call)) => {
                final_calls.insert(call);
            }
        }
    }
}

impl<'a> Walk<'a> {
    fn new(
        surroundings: Surroundings<'a>,
        range: Range<u64>,
        final_calls: &'a FxHashSet<u64>,
        path: Path,
    ) -> Self {
        Self {
            pending: BTreeMap::from([(range.start, path)]),
            surroundings,
            range,
            final_calls,
            calls: Calls::default(),
            undecided: BTreeMap::new(),
            lost: false,
            walked: Walked::default(),
        }
    }

    fn function(&mut self) -> Result<(), Overrun> {
        self.blocks()?;
        while let Some((target, path)) = self.undecided.pop_first() {
            if !self.walked.holds(target) {
                self.decide(target, path);
                self.blocks()?;
            }
        }
        Ok(())
    }

    /// Follows undecided jumps too.
    fn everything(&mut self) -> Result<(), Overrun> {
        self.blocks()?;
        while let Some((target, path)) = self.undecided.pop_first() {
            self.pending.insert(target, path);
            self.blocks()?;
        }
        Ok(())
    }

    fn blocks(&mut self) -> Result<(), Overrun> {
        while let Some((start, path)) = self.pending.pop_first() {
            self.block(start, path)?;
        }
        Ok(())
    }

    /// Follows the code from `start` until control leaves or reaches code taken before.
    fn block(&mut self, start: u64, mut path: Path) -> Result<(), Overrun> {
        if self.walked.holds(start) {
            return Ok(());
        }
        let next = self.walked.stretches.range(start..).next();
        let end = next.map_or(self.range.end, |(&next, _)| next);
        let mut pc = start;
        let mut step = Ok(true);
        while let Ok(true) = step
            && pc < end
            && let Some(instruction) = self.surroundings.instruction(pc)
        {
            step = self.step(pc, instruction, &mut path);
            pc += 4;
        }
        self.walked.stretches.insert(start, pc);
        self.walked.returns |= step? && pc == self.range.end;
        Ok(())
    }

    /// Applies the instruction at `pc`, and returns whether control can go on to the next.
    fn step(&mut self, pc: u64, instruction: u32, path: &mut Path) -> Result<bool, Overrun> {
        match flow(instruction, pc) {
            Flow::Next => {
                if pc != self.range.start
                    && enters_function(instruction, &path.registers)
                    && let Some(call) = path.call
                {
                    return Err(self.calls.overrun(call));
                }
                self.compute(pc, instruction, path);
                Ok(true)
            }
            Flow::Conditional(target) => {
                let (taken, fallen) = path.registers.branched(instruction);
                self.inner(
                    target,
                    Path {
                        registers: taken,
                        call: path.call,
                    },
                );
                path.registers = fallen;
                Ok(true)
            }
            Flow::Branch(target) => {
                if let Some(moved) = self.surroundings.detour(pc, target) {
                    self.compute(pc, moved, path);
                    return Ok(true);
                }
                self.jump(pc, target, path)?;
                Ok(false)
            }
            Flow::Call(target) => {
                self.walked.functions.push(target);
                self.walked.called.push(target);
                if let Some(fragment) = self.surroundings.fragment(target) {
                    self.follow(fragment, path);
                    return Ok(true);
                }
                let returns = self.call(pc, path);
                Ok(returns && !self.surroundings.endless.contains(&target))
            }
            Flow::IndirectCall(register) => {
                let endless = self.is_endless(path.registers.get(register));
                Ok(self.call(pc, path) && !endless)
            }
            Flow::Jump(register) => {
                self.jump_to(path.registers.get(register), path)?;
                Ok(false)
            }
            Flow::Return(register) => {
                let lost = usize::from(register) == LINK
                    && path.registers.get(register) == Value::Returned;
                if lost || path.registers.has_frame() {
                    if let Some(overrun) = self.calls.overrun_at(path.registers.stack(), path.call)
                    {
                        return Err(overrun);
                    }
                    self.walked.fragment = true;
                }
                self.walked.returns = true;
                Ok(false)
            }
            Flow::Stop => Ok(false),
        }
    }

    /// Whether a register holds the address of a function that never returns.
    fn is_endless(&self, value: Value) -> bool {
        matches!(value, Value::Loaded(Some(word)) if self.surroundings.endless.contains(&word))
    }

    fn compute(&mut self, pc: u64, instruction: u32, path: &mut Path) {
        let Some(computed) = path.registers.apply(instruction, pc) else {
            return;
        };
        let (address, is_function) = match computed {
            Computed::Pointer(address) => (address, true),
            // Linkers shorten a page and an offset to a `nop` and an `adr` when both are close.
            Computed::Label(address) => (
                address,
                self.surroundings.instruction(pc.wrapping_sub(4)) == Some(NOP),
            ),
            Computed::Read(address) => (address, false),
        };
        if self.surroundings.data.contains(address) {
            self.walked.references.push(address);
        } else if is_function {
            self.walked.pointers.push(address);
        }
    }

    /// Applies a callee that runs straight through to the caller's registers.
    fn follow(&mut self, fragment: Range<u64>, path: &mut Path) {
        path.registers.link();
        for pc in fragment.step_by(4) {
            if let Some(instruction) = self.surroundings.instruction(pc) {
                path.registers.apply(instruction, pc);
            }
        }
    }

    /// Returns whether the call at `pc` returns.
    fn call(&mut self, pc: u64, path: &mut Path) -> bool {
        let stack = path.registers.stack();
        path.call = Some(self.calls.push(pc + 4, stack, path.call));
        path.registers.call();
        !self.final_calls.contains(&(pc + 4))
    }
}
