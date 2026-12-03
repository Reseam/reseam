// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::ops::Range;

use super::flow::ControlFlow;
use crate::instruction::Instruction;
use crate::instruction::branch::Addresses;
use crate::model::code::CodeItem;

/// How many instructions a handler may run before releasing its lock: a `move-exception` and a
/// `goto` in what compilers emit, with room to spare.
const HANDLER_PREFIX: usize = 4;

impl CodeItem {
    /// Takes the instructions in `range` out of the try ranges whose handler releases a lock the
    /// method no longer holds when it reaches them. Compilers end a `synchronized` block's
    /// catch-all range after its `monitor-exit` and the return or jump that follows, so code
    /// placed there would release the lock a second time when it throws.
    pub fn exclude_from_released_locks(&mut self, range: Range<usize>) {
        if range.is_empty() || self.tries.is_empty() {
            return;
        }
        let Some(flow) = ControlFlow::new(self) else {
            return;
        };
        let addresses = Addresses::of(&self.instructions);
        let released: Vec<usize> = self
            .catch_handlers
            .iter()
            .enumerate()
            .filter_map(|(index, handler)| {
                let handler = addresses.index_of(handler.catch_all_addr?)?;
                let lock = self.lock_released_by(&flow, handler)?;
                (!self.may_hold(&flow, range.start, lock)).then_some(index)
            })
            .collect();
        if released.is_empty() {
            return;
        }
        self.exclude_from_tries_where(range, |item| released.contains(&item.handler_idx));
    }

    /// The register a handler starting at instruction `handler` releases its lock from before
    /// anything else that could throw.
    fn lock_released_by(&self, flow: &ControlFlow, handler: usize) -> Option<u8> {
        let mut index = handler;
        for _ in 0..HANDLER_PREFIX {
            match &self.instructions[index] {
                Instruction::MonitorExit { ref_ } => return Some(*ref_),
                Instruction::MoveException { .. }
                | Instruction::Nop
                | Instruction::Goto { .. }
                | Instruction::Goto16 { .. }
                | Instruction::Goto32 { .. } => match flow.successors(index) {
                    [next] => index = *next as usize,
                    _ => return None,
                },
                _ => return None,
            }
        }
        None
    }

    /// Whether a path into instruction `index` may still hold the lock in register `lock`:
    /// walking back, it meets that register's `monitor-enter` before its `monitor-exit`. A path
    /// that meets neither never took the lock.
    fn may_hold(&self, flow: &ControlFlow, index: usize, lock: u8) -> bool {
        let mut visited = vec![false; self.instructions.len()];
        let mut pending = vec![index];
        while let Some(current) = pending.pop() {
            for &previous in flow.predecessors(current) {
                let previous = previous as usize;
                // A throwing instruction hands its handler the locks it held before it ran.
                if flow.successors(previous).contains(&(current as u32)) {
                    match &self.instructions[previous] {
                        Instruction::MonitorExit { ref_ } if *ref_ == lock => continue,
                        Instruction::MonitorEnter { ref_ } if *ref_ == lock => return true,
                        _ => {}
                    }
                }
                if !std::mem::replace(&mut visited[previous], true) {
                    pending.push(previous);
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
