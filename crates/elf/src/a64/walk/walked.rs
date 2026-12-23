// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::BTreeMap;
use std::ops::Range;

use super::flow::{Flow, flow};
use super::surroundings::Surroundings;

/// The code of one function, and what it leads to.
#[derive(Default)]
pub(super) struct Walked {
    /// The start of each stretch of code execution reaches, with its end.
    pub(super) stretches: BTreeMap<u64, u64>,
    /// Other functions the code calls or jumps to.
    pub(super) functions: Vec<u64>,
    /// Addresses the code computes as it does a function's.
    pub(super) pointers: Vec<u64>,
    /// The addresses in loaded data the code computes.
    pub(super) references: Vec<u64>,
    /// Functions the code calls and then goes on, and those it jumps to and never comes back from.
    pub(super) called: Vec<u64>,
    pub(super) left_for: Vec<u64>,
    /// Whether the code may return, or go where the walk cannot follow.
    pub(super) returns: bool,
    /// Addresses the code computes and jumps to. Compilers reach functions by branches, so these
    /// are labels.
    pub(super) labels: Vec<u64>,
    /// Whether the code cannot be a whole function: it returns with a frame it did not take down,
    /// takes down one it did not set up, or jumps to a label outside its range.
    pub(super) fragment: bool,
    /// Whether some jump leads to code of the function that the walk could not tell.
    pub(super) incomplete: bool,
    /// Where branches lead that can only stay in the function.
    pub(super) branches: Vec<u64>,
}

impl Walked {
    pub(super) fn end(&self) -> u64 {
        self.stretches.last_key_value().map_or(0, |(_, &end)| end)
    }

    pub(super) fn holds(&self, address: u64) -> bool {
        self.stretches
            .range(..=address)
            .next_back()
            .is_some_and(|(_, &end)| address < end)
    }
}

/// What stays of a function's walk while others are walked, in as little memory as it takes: a
/// large library has hundreds of thousands of functions.
pub(super) struct Reached {
    /// The stretches of code execution reaches, in address order.
    pub(super) stretches: Box<[Range<u64>]>,
    /// The addresses in loaded data the code computes.
    pub(super) references: Box<[u64]>,
    branches: Box<[u64]>,
    pub(super) incomplete: bool,
}

impl From<Walked> for Reached {
    fn from(walked: Walked) -> Self {
        let mut stretches: Vec<Range<u64>> = Vec::new();
        for (start, end) in walked.stretches {
            match stretches.last_mut() {
                Some(last) if last.end == start => last.end = end,
                _ => stretches.push(start..end),
            }
        }
        Self {
            stretches: stretches.into(),
            references: walked.references.into(),
            branches: walked.branches.into(),
            incomplete: walked.incomplete,
        }
    }
}

impl Reached {
    pub(super) fn end(&self) -> u64 {
        self.stretches.last().map_or(0, |stretch| stretch.end)
    }

    /// Whether `address` is a place inside the function. Code that only follows a call is not,
    /// since the call may never return and another function start there.
    pub(super) fn holds_label(&self, address: u64, surroundings: &Surroundings<'_>) -> bool {
        let after_call = || {
            let call = address.wrapping_sub(4);
            let flow = surroundings.instruction(call).map(|word| flow(word, call));
            matches!(flow, Some(Flow::Call(_) | Flow::IndirectCall(_)))
        };
        self.holds(address) && (self.branches.contains(&address) || !after_call())
    }

    pub(super) fn holds(&self, address: u64) -> bool {
        let after = self
            .stretches
            .partition_point(|stretch| stretch.start <= address);
        after > 0 && address < self.stretches[after - 1].end
    }
}
