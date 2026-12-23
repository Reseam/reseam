// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Finding the functions no unwind table records, by following the library's code.
//!
//! The walk starts from the functions the library records, in its symbols, in the pointers the
//! loader relocates and in its unwind table if it has one, and goes on to those their code calls,
//! jumps to and points at. An address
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

use std::ops::Range;

use discovery::Discovery;

use super::branch::conditional_branches;
use crate::error::Result;
use crate::file::ElfImage;
use crate::references::References;
use crate::{Branch, Function, InstructionSet};

/// Every function the library's code reaches, and the data addresses it computes.
pub(crate) struct CodeWalk {
    /// The functions by address.
    functions: Vec<Function>,
    /// The code execution reaches in them, by address.
    stretches: Vec<Range<u64>>,
    pub(crate) references: References,
}

impl CodeWalk {
    pub(crate) fn new(image: &ElfImage) -> Result<Self> {
        let reached = Discovery::new(image)?.run();
        let mut functions = Vec::with_capacity(reached.len());
        let mut stretches =
            Vec::with_capacity(reached.values().map(|code| code.stretches.len()).sum());
        let references = References::new(reached.into_iter().flat_map(|(entry, code)| {
            let function = Function {
                address: entry,
                size: code.end() - entry,
                instruction_set: InstructionSet::A64,
            };
            functions.push(function);
            stretches.extend(code.stretches);
            (code.references.into_iter()).map(move |target| Ok((target, Some(function))))
        }))?;
        Ok(Self {
            functions,
            stretches,
            references,
        })
    }

    /// The function whose code holds `address`.
    pub(crate) fn function(&self, address: u64) -> Option<Function> {
        let after = (self.stretches).partition_point(|stretch| stretch.start <= address);
        let stretch = &self.stretches[after.checked_sub(1)?];
        let function =
            (self.functions).partition_point(|function| function.address <= stretch.start) - 1;
        stretch.contains(&address).then(|| self.functions[function])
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
