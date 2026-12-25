// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use rustc_hash::FxHashSet;

use crate::Function;
use crate::error::Result;

/// Every address in loaded data the library's code computes, with the function computing it,
/// sorted so each lookup by string is a search.
pub(crate) struct References {
    /// The functions that compute an address, once each.
    functions: Vec<Function>,
    /// Each computed address and the index of the function computing it, by address.
    placed: Vec<(u64, u32)>,
    /// The addresses computed by code no function is known to hold.
    unplaced: Vec<u64>,
}

impl References {
    /// Indexes each computed address and the function computing it, if known, as they are found. A
    /// function's references arrive together, so it is kept once.
    pub(crate) fn new(
        found: impl IntoIterator<Item = Result<(u64, Option<Function>)>>,
    ) -> Result<Self> {
        let mut functions: Vec<Function> = Vec::new();
        let mut placed = Vec::new();
        let mut unplaced = Vec::new();
        for found in found {
            let (target, function) = found?;
            let Some(function) = function else {
                unplaced.push(target);
                continue;
            };
            if functions.last() != Some(&function) {
                functions.push(function);
            }
            placed.push((target, (functions.len() - 1) as u32));
        }
        placed.sort_unstable();
        Ok(Self {
            functions,
            placed,
            unplaced,
        })
    }

    /// How often code no function is known to hold computes one of `targets`.
    pub(crate) fn unplaced(&self, targets: &FxHashSet<u64>) -> usize {
        self.unplaced
            .iter()
            .filter(|target| targets.contains(target))
            .count()
    }

    /// The functions whose code computes one of `targets`, once for each reference.
    pub(crate) fn referencing(&self, targets: &FxHashSet<u64>) -> Vec<Function> {
        targets
            .iter()
            .flat_map(|&target| {
                let first = self
                    .placed
                    .partition_point(|&(address, _)| address < target);
                self.placed[first..]
                    .iter()
                    .take_while(move |&&(address, _)| address == target)
            })
            .map(|&(_, function)| self.functions[function as usize])
            .collect()
    }
}
