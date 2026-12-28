// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

mod calls;
mod field_accesses;
mod instructions;
mod methods;

use std::collections::HashSet;
use std::hash::Hash;

use super::{InstructionLocation, MethodLocation, PatchContext};
use crate::error::Result;
use reseam_dex::{
    DexFile, Instruction, InstructionSite, MethodHit, RefKey, RefQuery, map_in_order,
};
use tracing::debug;

type DexResult<T> = reseam_dex::Result<T>;

impl PatchContext<'_> {
    /// The index and reference of each instruction of `method` that `reference` finds one in.
    fn references_in<I>(
        &mut self,
        method: MethodLocation,
        reference: impl Fn(&Instruction) -> Option<I>,
    ) -> Result<Vec<(usize, I)>> {
        let code = self
            .read_method(method)?
            .and_then(|(_, method)| method.code.as_deref());
        Ok(code.map_or_else(Vec::new, |code| {
            code.instructions()
                .iter()
                .enumerate()
                .filter_map(|(index, instruction)| Some((index, reference(instruction)?)))
                .collect()
        }))
    }

    /// What `scan` finds in each DEX of the app, in DEX order.
    pub(super) fn scan_all<T: Send>(
        &self,
        what: &str,
        reach: Reach,
        scan: impl Fn(usize, &DexFile) -> DexResult<Vec<T>> + Sync,
    ) -> Result<Vec<T>> {
        debug!(what, "full scan");
        let files = self.dex().iter().enumerate();
        let hits = match reach {
            Reach::Seeded => files
                .map(|(index, dex)| scan(index, dex))
                .collect::<DexResult<Vec<_>>>()?,
            Reach::WholeFile => {
                let (indexed, unindexed): (Vec<_>, Vec<_>) =
                    files.partition(|(_, dex)| dex.is_indexed());
                let mut hits = map_in_order(indexed.len(), |file| {
                    let (index, dex) = indexed[file];
                    Ok((index, scan(index, dex)?))
                })
                .into_iter()
                .collect::<DexResult<Vec<_>>>()?;
                for (index, dex) in unindexed {
                    hits.push((index, scan(index, dex)?));
                }
                hits.sort_unstable_by_key(|&(index, _)| index);
                hits.into_iter().map(|(_, hits)| hits).collect()
            }
        };
        Ok(hits.into_iter().flatten().collect())
    }
}

/// How much of each DEX a scan reads before the reference index narrows it.
#[derive(Clone, Copy)]
pub(super) enum Reach {
    /// A sorted lookup names what to find. Such a scan is over before the
    /// thread pool could take it, so the files are scanned in turn on the
    /// calling thread, and each scan goes to the pool only when it is large.
    Seeded,
    /// A pass over an id table, the strings or every class. The files are
    /// scanned together, except those without a reference index: a scan can
    /// build it, which reads the whole file, so those go one at a time.
    WholeFile,
}

impl Reach {
    /// The reach of a member query: a named owner is a sorted range of the id
    /// table, anything else a pass over it.
    pub(super) fn of_owner(owner: Option<&str>) -> Self {
        match owner {
            Some(_) => Self::Seeded,
            None => Self::WholeFile,
        }
    }
}

/// A method reference to find calls to. Unset parts match anything;
/// `required_parameters` must each appear somewhere in the parameter list, and the
/// owner must be assignable to each of `owner_assignable_to`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MethodRefQuery<'a> {
    pub owner: Option<&'a str>,
    pub name: Option<&'a str>,
    pub return_type: Option<&'a str>,
    pub parameters: Option<&'a [&'a str]>,
    pub required_parameters: &'a [&'a str],
    pub parameter_count: Option<usize>,
    pub owner_assignable_to: &'a [&'a str],
}

/// A field reference to find reads and writes of. Unset parts match anything.
pub struct FieldRefQuery<'a> {
    pub owner: Option<&'a str>,
    pub name: Option<&'a str>,
    pub field_type: Option<&'a str>,
}

pub(super) struct Unresolved;

pub(super) fn resolve<T>(
    value: Option<&str>,
    find: impl FnOnce(&str) -> Option<T>,
) -> std::result::Result<Option<T>, Unresolved> {
    value.map_or(Ok(None), |value| find(value).map(Some).ok_or(Unresolved))
}

pub(super) fn method_location(dex_idx: usize, hit: &MethodHit) -> MethodLocation {
    MethodLocation {
        dex_idx,
        class_idx: hit.class_idx,
        method_idx: hit.method_pos,
        kind: hit.kind,
    }
}

pub(super) fn instruction_location(
    dex_idx: usize,
    site: &InstructionSite<'_>,
) -> InstructionLocation {
    InstructionLocation {
        method: MethodLocation {
            dex_idx,
            class_idx: site.class_idx,
            method_idx: site.method_pos,
            kind: site.kind,
        },
        insn_idx: site.insn_idx,
    }
}

/// The instructions of `dex` whose reference is one of `members`.
pub(super) fn sites_of<I: Copy + Eq + Hash + Sync>(
    dex_idx: usize,
    dex: &DexFile,
    members: &HashSet<I>,
    key: impl Fn(I) -> RefKey,
    reference: impl Fn(&InstructionSite<'_>) -> Option<I> + Sync,
) -> reseam_dex::Result<Vec<InstructionLocation>> {
    if members.is_empty() {
        return Ok(Vec::new());
    }
    let query = RefQuery::any_of(members.iter().copied().map(key));
    dex.scan_instructions(&query, |site| {
        members
            .contains(&reference(site)?)
            .then(|| instruction_location(dex_idx, site))
    })
}
