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

/// Where counting stops for a method that takes a lock in a loop without releasing it.
const MOST_LOCKS: u32 = 16;

impl CodeItem {
    /// Takes the instructions in `range` out of the try ranges whose handler releases a lock, when
    /// the method can hold none there. Compilers end a `synchronized` block's catch-all range after
    /// its `monitor-exit` and the return or jump that follows, so code placed there would release
    /// the lock a second time when it throws, which fails verification.
    pub fn exclude_from_released_locks(&mut self, range: Range<usize>) {
        if range.is_empty() || self.tries.is_empty() {
            return;
        }
        let Some(flow) = ControlFlow::new(self) else {
            return;
        };
        if self.held_locks(&flow)[range.start] != Some(0) {
            return;
        }
        let addresses = Addresses::of(&self.instructions);
        let released: Vec<usize> = self
            .catch_handlers
            .iter()
            .enumerate()
            .filter(|(_, handler)| {
                handler
                    .catch_all_addr
                    .and_then(|addr| addresses.index_of(addr))
                    .is_some_and(|handler| self.lock_released_by(&flow, handler).is_some())
            })
            .map(|(index, _)| index)
            .collect();
        self.exclude_from_tries_where(range, |item| released.contains(&item.handler_idx));
    }

    /// The most locks any path may hold before each instruction; `None` for one nothing reaches.
    fn held_locks(&self, flow: &ControlFlow) -> Vec<Option<u32>> {
        let mut held = vec![None; self.instructions.len()];
        held[0] = Some(0);
        let mut pending = vec![0];
        while let Some(index) = pending.pop() {
            let before: u32 = held[index].expect("a pending instruction was reached");
            let (after, thrown) = match &self.instructions[index] {
                Instruction::MonitorEnter { .. } => ((before + 1).min(MOST_LOCKS), before),
                Instruction::MonitorExit { .. } => {
                    (before.saturating_sub(1), before.saturating_sub(1))
                }
                _ => (before, before),
            };
            let normal = flow.successors(index).iter().map(|&next| (next, after));
            let handlers = flow.handlers(index).iter().map(|&next| (next, thrown));
            for (next, locks) in normal.chain(handlers) {
                let next = next as usize;
                if held[next].is_none_or(|known| known < locks) {
                    held[next] = Some(locks);
                    pending.push(next);
                }
            }
        }
        held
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
}

#[cfg(test)]
mod tests;
