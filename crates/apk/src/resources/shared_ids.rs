// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Entry ids are shared by every table of an app. The platform merges the
//! base's table and each split's under one package, so an id names one
//! resource whichever table holds it.

use rustc_hash::FxHashMap;

use super::ResourceTable;
use super::package::ResPackage;
use crate::error::Result;

/// How many entries each type holds, keyed by package id and resource type id.
#[derive(Debug, Clone, Default)]
pub(crate) struct EntryCounts(FxHashMap<(u32, u8), usize>);

impl EntryCounts {
    /// Counts `table`'s entries too, keeping the larger count of each type.
    pub(crate) fn cover(&mut self, table: &ResourceTable) -> Result<()> {
        for package in &table.packages {
            for (type_id, len) in package.type_lens() {
                let count = self
                    .0
                    .entry((package.id, package.resource_type_id(type_id)?))
                    .or_default();
                *count = (*count).max(len);
            }
        }
        Ok(())
    }

    /// How many entries `package`'s local type `type_id` holds.
    pub(super) fn count(&self, package: &ResPackage, type_id: u8) -> Result<usize> {
        let key = (package.id, package.resource_type_id(type_id)?);
        Ok(self.0.get(&key).copied().unwrap_or(0))
    }
}

impl ResourceTable {
    /// Tells the table how many entries the app's other tables hold, so a new
    /// entry takes an id none of them uses.
    pub(crate) fn set_entries_elsewhere(&mut self, counts: EntryCounts) {
        self.elsewhere = counts;
    }
}
