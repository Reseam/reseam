// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use smallvec::SmallVec;

use super::{RefKey, RefQuery, Slot};
use crate::model::class::ClassData;

/// The references of a resident class, which the file's index does not cover:
/// the methods holding each method, field, string and literal.
#[derive(Debug, Clone)]
pub(crate) struct ClassRefs {
    methods: Held<u32>,
    fields: Held<u32>,
    strings: Held<u32>,
    literals: Held<i64>,
}

/// One entry for each key a method holds, ascending by key and then by the
/// method's position.
#[derive(Debug, Clone)]
struct Held<K> {
    keys: Vec<K>,
    positions: Vec<Slot>,
}

impl<K: Copy + Ord> Held<K> {
    fn new(mut held: Vec<(K, Slot)>) -> Self {
        held.sort_unstable();
        held.dedup();
        let (mut keys, mut positions): (Vec<K>, Vec<Slot>) = held.into_iter().unzip();
        keys.shrink_to_fit();
        positions.shrink_to_fit();
        Self { keys, positions }
    }

    /// The positions of the methods holding `key`, ascending.
    fn holding(&self, key: K) -> &[Slot] {
        let start = self.keys.partition_point(|&held| held < key);
        let len = self.keys[start..].partition_point(|&held| held == key);
        &self.positions[start..start + len]
    }

    fn heap_bytes(&self) -> usize {
        self.keys.len() * size_of::<K>() + self.positions.len() * size_of::<Slot>()
    }
}

impl ClassRefs {
    /// Each instruction contributes by the rule the file index uses: its
    /// method, field or string reference, else its literal.
    pub(crate) fn of(data: &ClassData) -> Self {
        let (mut methods, mut fields, mut strings, mut literals) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (position, encoded) in data
            .direct_methods
            .iter()
            .chain(&data.virtual_methods)
            .enumerate()
        {
            let position = Slot::try_from(position).expect("a class defines at most 65536 methods");
            let Some(code) = &encoded.code else {
                continue;
            };
            for instruction in &code.instructions {
                if let Some(method) = instruction.method_ref() {
                    methods.push((method.0, position));
                } else if let Some(field) = instruction.field_ref() {
                    fields.push((field.0, position));
                } else if let Some(string) = instruction.string_ref() {
                    strings.push((string.0, position));
                } else if let Some(literal) = instruction.literal() {
                    literals.push((literal, position));
                }
            }
        }
        Self {
            methods: Held::new(methods),
            fields: Held::new(fields),
            strings: Held::new(strings),
            literals: Held::new(literals),
        }
    }

    /// The positions of the methods holding every `all` key of `query` and,
    /// when `any` is not empty, one of its keys.
    pub(crate) fn matching(&self, query: &RefQuery) -> SmallVec<[Slot; 4]> {
        query
            .holders(|key| match key {
                RefKey::Method(method) => self.methods.holding(method.0),
                RefKey::Field(field) => self.fields.holding(field.0),
                RefKey::String(string) => self.strings.holding(string.0),
                RefKey::Literal(literal) => self.literals.holding(literal),
            })
            .into_iter()
            .collect()
    }

    pub(crate) fn heap_bytes(&self) -> usize {
        self.methods.heap_bytes()
            + self.fields.heap_bytes()
            + self.strings.heap_bytes()
            + self.literals.heap_bytes()
    }
}
