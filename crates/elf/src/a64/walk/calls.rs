// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The calls on the paths through a function, and which of them never returned.

/// A call on the path to an instruction: where it returns, the stack pointer there, and the call
/// before it.
struct CallSite {
    address: u64,
    stack: Option<i64>,
    previous: Option<usize>,
}

/// The calls of one function. A path refers to its last one by index.
#[derive(Default)]
pub(super) struct Calls(Vec<CallSite>);

/// The walk has run past the function's end, after the call that returns to this address and
/// never does.
pub(super) struct Overrun(pub(super) u64);

impl Calls {
    /// Records a call that returns to `address`, `previous` being the one before it on the path.
    pub(super) fn push(
        &mut self,
        address: u64,
        stack: Option<i64>,
        previous: Option<usize>,
    ) -> usize {
        self.0.push(CallSite {
            address,
            stack,
            previous,
        });
        self.0.len() - 1
    }

    /// The overrun of code that can only be another function's when the path's last call is
    /// `call`.
    pub(super) fn overrun(&self, call: usize) -> Overrun {
        Overrun(self.0[call].address)
    }

    /// The overrun of code that leaves with the stack at `stack`, though it cannot be the
    /// function's own end. The call that never returned is the last one made with the stack
    /// there, since a function the walk ran into leaves the stack as it found it.
    pub(super) fn overrun_at(&self, stack: Option<i64>, call: Option<usize>) -> Option<Overrun> {
        let mut call = call;
        while let Some(site) = call.map(|index| &self.0[index]) {
            if site.stack == stack {
                return Some(Overrun(site.address));
            }
            call = site.previous;
        }
        None
    }
}
