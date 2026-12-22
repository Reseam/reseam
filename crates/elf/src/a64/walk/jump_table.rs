// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The jump tables of `switch` statements. The code checks an index, loads that entry of the
//! table, adds it to an address and jumps there.

use crate::a64::decode::sign_extend;
use crate::file::ElfImage;

/// A load indexed by a register: its entries' size in bytes and whether they are signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TableLoad {
    size: u8,
    signed: bool,
}

/// An entry of a table of `count` at `table`, at an index the code computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Entry {
    table: u64,
    count: u64,
    load: TableLoad,
}

/// How an entry is extended and scaled before it is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Scaling {
    /// The size in bytes of the signed part of the entry, when the addition extends one.
    signed: Option<u8>,
    shift: u8,
}

/// One of the addresses `base` plus a scaled entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct JumpTable {
    base: u64,
    entry: Entry,
    shift: u8,
}

/// `ldrb`, `ldrh`, `ldr` and their signed forms with a register index scaled to the entry size.
pub(super) fn table_load(instruction: u32) -> Option<TableLoad> {
    let scaled = instruction >> 12 & 1 == 1;
    let opc = instruction >> 22 & 0x3;
    let size = instruction >> 30;
    let is_load = instruction & 0x3f20_0c00 == 0x3820_0800 && opc != 0;
    (is_load && size < 3 && (scaled || size == 0)).then_some(TableLoad {
        size: 1 << size,
        signed: opc != 1,
    })
}

/// `add` of a 64-bit register, shifted left or extended.
pub(super) fn shifted_entry(instruction: u32) -> Option<Scaling> {
    if instruction & 0xffe0_0000 == 0x8b00_0000 {
        return Some(Scaling {
            signed: None,
            shift: (instruction >> 10 & 0x3f) as u8,
        });
    }
    let option = instruction >> 13 & 0x7;
    (instruction & 0xffe0_0000 == 0x8b20_0000).then_some(Scaling {
        signed: (4..7).contains(&option).then(|| 1 << (option - 4)),
        shift: (instruction >> 10 & 0x7) as u8,
    })
}

impl TableLoad {
    pub(super) fn entry(self, table: u64, count: u64) -> Entry {
        Entry {
            table,
            count,
            load: self,
        }
    }
}

impl Scaling {
    /// Whether the entry is added as it is, so it may be either operand.
    pub(super) fn is_plain(self) -> bool {
        self.shift == 0 && self.signed.is_none()
    }

    pub(super) fn table(self, base: u64, mut entry: Entry) -> JumpTable {
        entry.load.signed |= self.signed == Some(entry.load.size);
        JumpTable {
            base,
            entry,
            shift: self.shift,
        }
    }
}

impl JumpTable {
    /// Every address the table jumps to, or `None` when the library does not store the table.
    pub(super) fn targets(self, image: &ElfImage) -> Option<Vec<u64>> {
        let size = usize::from(self.entry.load.size);
        let length = usize::try_from(self.entry.count).ok()?.checked_mul(size)?;
        let bytes = image.loaded(self.entry.table, length).ok()?;
        Some(
            bytes
                .chunks_exact(size)
                .map(|entry| {
                    let value = entry
                        .iter()
                        .rev()
                        .fold(0, |value, &byte| value << 8 | u64::from(byte));
                    let value = if self.entry.load.signed {
                        sign_extend(value, size as u32 * 8)
                    } else {
                        value as i64
                    };
                    self.base.wrapping_add_signed(value << self.shift)
                })
                .collect(),
        )
    }
}
