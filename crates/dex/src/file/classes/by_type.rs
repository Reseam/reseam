// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::ClassTable;
use crate::model::TypeIdx;

/// Each class's position by its type, sorted by type.
#[derive(Debug, Clone)]
pub(super) struct TypeIndex {
    pub(super) ordered: Vec<(TypeIdx, u32)>,
    /// The class granted mutably last, with the type it is listed under. Its
    /// holder can change the type, so lookups read this one class directly.
    granted: Option<(u32, TypeIdx)>,
}

impl TypeIndex {
    /// Notes that the class at `slot`, of type `type_idx`, is granted, after
    /// listing the class granted before under the type it has now.
    pub(super) fn grant(&mut self, slot: u32, type_idx: TypeIdx, current: impl Fn(u32) -> TypeIdx) {
        let Some((granted, listed)) = self.granted else {
            self.granted = Some((slot, type_idx));
            return;
        };
        if granted == slot {
            return;
        }
        let now = current(granted);
        if now != listed {
            self.ordered.retain(|&entry| entry != (listed, granted));
            let at = self.ordered.partition_point(|&(type_, _)| type_ < now);
            self.ordered.insert(at, (now, granted));
        }
        self.granted = Some((slot, type_idx));
    }
}

impl ClassTable {
    pub fn index_of_type(&self, type_idx: TypeIdx) -> Option<usize> {
        let index = self.by_type.get_or_init(|| {
            let mut ordered: Vec<_> = self
                .headers()
                .enumerate()
                .map(|(i, header)| (header.class_type, i as u32))
                .collect();
            ordered.sort_unstable_by_key(|&(type_, _)| type_);
            TypeIndex {
                ordered,
                granted: None,
            }
        });
        let granted = index.granted.map(|(slot, _)| slot);
        if let Some(slot) = granted
            && self.header(slot as usize).class_type == type_idx
        {
            return Some(slot as usize);
        }
        let first = index
            .ordered
            .partition_point(|&(type_, _)| type_ < type_idx);
        index.ordered[first..]
            .iter()
            .take_while(|&&(type_, _)| type_ == type_idx)
            .find(|&&(_, slot)| Some(slot) != granted)
            .map(|&(_, slot)| slot as usize)
    }
}
