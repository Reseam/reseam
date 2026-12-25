// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Finding the functions of a library that has no unwind table, by following its code.
//!
//! The walk starts from the functions the library records, in its symbols and in the pointers the
//! loader relocates, and goes on to those their code calls, jumps to and points at. An address
//! belongs to a function only when execution reaches it from that function's entry. Code nothing
//! leads to belongs to none, since it may be a function nobody could name the start of.

mod calls;
mod comparison;
mod derive;
mod discovery;
mod effects;
mod flow;
mod function;
mod jump_table;
mod registers;
mod surroundings;
mod value;
mod walked;

use std::collections::BTreeMap;
use std::ops::Range;

use discovery::Discovery;
use walked::Walked;

use super::branch::conditional_branches;
use crate::error::Result;
use crate::file::ElfImage;
use crate::references::References;
use crate::{Branch, Function, InstructionSet};

/// Every function the library's code reaches, and the data addresses it computes.
pub(crate) struct CodeWalk {
    /// The functions by entry.
    functions: BTreeMap<u64, Walked>,
    pub(crate) references: References,
}

impl CodeWalk {
    pub(crate) fn new(image: &ElfImage) -> Result<Self> {
        let mut discovery = Discovery::new(image)?;
        discovery.run();
        let mut functions = discovery.functions;
        let references = References::new(functions.iter_mut().flat_map(|(&entry, walked)| {
            let function = bounds(entry, walked);
            std::mem::take(&mut walked.references)
                .into_iter()
                .map(move |target| Ok((target, Some(function))))
        }))?;
        Ok(Self {
            functions,
            references,
        })
    }

    /// The function whose code holds `address`.
    pub(crate) fn function(&self, address: u64) -> Option<Function> {
        let (&entry, walked) = self.functions.range(..=address).next_back()?;
        walked.holds(address).then(|| bounds(entry, walked))
    }

    /// The conditional branches lying wholly in `range`, leaving out code no function is known to
    /// hold.
    pub(crate) fn conditional_branches(
        &self,
        image: &ElfImage,
        range: Range<u64>,
    ) -> Result<Vec<Branch>> {
        let mut branches = conditional_branches(image, range)?;
        branches.retain(|branch| self.function(branch.address).is_some());
        Ok(branches)
    }
}

fn bounds(entry: u64, walked: &Walked) -> Function {
    Function {
        address: entry,
        size: walked.end() - entry,
        instruction_set: InstructionSet::A64,
    }
}
