// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::wire::RawCodeItemHeader;
use reseam_bytes::read_ref;
use std::ops::{ControlFlow, Range};

use rayon::prelude::*;

use super::postings::Postings;
use super::{PoolKeys, RefIndex, Slot};
use crate::error::{DexError, Result, invalid};
use crate::file::ClassTable;
use crate::instruction::stream::walk_instructions;
use crate::model::class::MethodKind;
use crate::options::ParseOptions;
use crate::parallel::map_in_order;
use crate::read::class::ClassDataCursor;

/// Classes one task walks before their references move into exact-size
/// buffers. A worker holds one chunk's growing buffers at a time, so the
/// memory they leave with the allocator stays small.
const CHUNK: usize = 128;

/// The references of a run of classes, method positions counted from the
/// chunk's first method.
struct ChunkRefs {
    /// How many methods each class defines.
    methods: Vec<u32>,
    /// Pool key and position, packed by [`pack`].
    pool: Vec<u64>,
    literals: Vec<(i64, Slot)>,
}

/// Every source method's references, by chunk in class order.
struct Refs {
    class_start: Vec<u32>,
    /// The slot of each chunk's first method.
    bases: Vec<u32>,
    pool: Vec<Vec<u64>>,
    literals: Vec<Vec<(i64, Slot)>>,
}

/// A key and slot in one integer.
fn pack(key: usize, slot: Slot) -> u64 {
    (key as u64) << 16 | u64::from(slot)
}

fn unpack(packed: u64) -> (usize, Slot) {
    ((packed >> 16) as usize, packed as Slot)
}

/// The slot of the method at `position` of the chunk whose first is at `base`.
fn slot(base: u32, position: Slot) -> Slot {
    Slot::try_from(base + u32::from(position)).expect("the slots were checked to fit")
}

impl RefIndex {
    pub(crate) fn build(classes: &ClassTable, keys: PoolKeys, opts: ParseOptions) -> Result<Self> {
        let refs = collect(classes, &keys, opts)?;
        let pools = Postings::counted(
            keys.end,
            refs.pool.iter().zip(&refs.bases).flat_map(|(pool, &base)| {
                pool.iter().map(move |&packed| {
                    let (key, position) = unpack(packed);
                    (key, slot(base, position))
                })
            }),
        );
        let mut literal_values: Vec<i64> = refs
            .literals
            .iter()
            .flatten()
            .map(|&(value, _)| value)
            .collect();
        literal_values.par_sort_unstable();
        literal_values.dedup();
        literal_values.shrink_to_fit();
        // Each chunk gives way to its keyed form, so the values are looked up
        // once, across the pool, and the pairs shrink as they go.
        let keyed: Vec<Vec<(u32, Slot)>> = refs
            .literals
            .into_par_iter()
            .zip(&refs.bases)
            .map(|(literals, &base)| {
                literals
                    .into_iter()
                    .map(|(value, position)| {
                        let key = literal_values
                            .binary_search(&value)
                            .expect("every literal value was collected");
                        (key as u32, slot(base, position))
                    })
                    .collect()
            })
            .collect();
        let literals = Postings::counted(
            literal_values.len(),
            keyed
                .iter()
                .flatten()
                .map(|&(key, slot)| (key as usize, slot)),
        );
        Ok(Self {
            class_start: refs.class_start,
            uncovered: classes.resident_indices().to_vec(),
            keys,
            pools,
            literal_values,
            literals,
        })
    }
}

fn collect(table: &ClassTable, keys: &PoolKeys, opts: ParseOptions) -> Result<Refs> {
    let classes = table.len();
    let chunks: Vec<ChunkRefs> = map_in_order(classes.div_ceil(CHUNK), |chunk| {
        let start = chunk * CHUNK;
        chunk_refs(table, keys, opts, start..(start + CHUNK).min(classes))
    })
    .into_iter()
    .collect::<Result<_>>()?;
    let mut refs = Refs {
        class_start: Vec::with_capacity(classes + 1),
        bases: Vec::with_capacity(chunks.len()),
        pool: Vec::with_capacity(chunks.len()),
        literals: Vec::with_capacity(chunks.len()),
    };
    let mut next = 0u32;
    for chunk in chunks {
        refs.bases.push(next);
        for count in chunk.methods {
            refs.class_start.push(next);
            next += count;
        }
        if next > u32::from(Slot::MAX) + 1 {
            return Err(too_many_methods());
        }
        refs.pool.push(chunk.pool);
        refs.literals.push(chunk.literals);
    }
    refs.class_start.push(next);
    Ok(refs)
}

fn too_many_methods() -> DexError {
    invalid("class data", "a DEX defines more than 65536 methods")
}

fn chunk_refs(
    table: &ClassTable,
    keys: &PoolKeys,
    opts: ParseOptions,
    classes: Range<usize>,
) -> Result<ChunkRefs> {
    let mut refs = ChunkRefs {
        methods: Vec::with_capacity(classes.len()),
        pool: Vec::new(),
        literals: Vec::new(),
    };
    let mut method = MethodRefs::default();
    let mut position = 0u32;
    let buf = table.raw_bytes();
    for class_idx in classes {
        let Some(offset) = table.class_data_offset(class_idx) else {
            refs.methods.push(0);
            continue;
        };
        let mut cursor = ClassDataCursor::new(buf, offset as usize, opts)?;
        cursor.skip_fields()?;
        let first = position;
        for kind in MethodKind::ALL {
            let _: ControlFlow<()> = cursor.methods(cursor.counts.methods(kind), |header| {
                if header.code_off != 0 {
                    let at = Slot::try_from(position).map_err(|_| too_many_methods())?;
                    method.collect(buf, header.code_off, keys)?;
                    refs.pool
                        .extend(method.pool.iter().map(|&key| pack(key, at)));
                    refs.literals
                        .extend(method.literals.iter().map(|&value| (value, at)));
                }
                position += 1;
                Ok(ControlFlow::Continue(()))
            })?;
        }
        refs.methods.push(position - first);
    }
    refs.pool.shrink_to_fit();
    refs.literals.shrink_to_fit();
    Ok(refs)
}

/// One method's distinct references, reused across methods.
#[derive(Default)]
struct MethodRefs {
    pool: Vec<usize>,
    literals: Vec<i64>,
}

impl MethodRefs {
    fn collect(&mut self, buf: &[u8], code_off: u32, keys: &PoolKeys) -> Result<()> {
        self.pool.clear();
        self.literals.clear();
        let base = code_off as usize;
        let header: &RawCodeItemHeader = read_ref(buf, base, "code item")?;
        let insns_size = header.insns_size.get() as usize;
        let mut outside = None;
        walk_instructions(
            buf,
            base + size_of::<RawCodeItemHeader>(),
            insns_size,
            |insn| {
                if let Some((pool, id)) = insn.member_or_string_ref(buf) {
                    let Some(key) = keys.pool_key(pool, id) else {
                        outside = Some(id);
                        return false;
                    };
                    self.pool.push(key);
                } else if let Some(value) = insn.literal(buf) {
                    self.literals.push(value);
                }
                true
            },
        )?;
        if let Some(id) = outside {
            return Err(invalid(
                "references",
                format!("reference {id} is outside its pool"),
            ));
        }
        self.pool.sort_unstable();
        self.pool.dedup();
        self.literals.sort_unstable();
        self.literals.dedup();
        Ok(())
    }
}
