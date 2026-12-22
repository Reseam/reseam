// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The words the dynamic linker moves by the library's load address. A library stores pointers to
//! its own code this way, in vtables, callback tables and `.init_array`. A relocation holds the
//! pointer itself, or leaves it in the word it moves.

use crate::class::Class;
use crate::dwarf::Reader;
use crate::error::{Result, invalid};
use crate::file::{ElfImage, Machine};

const SECTION_RELA: u32 = 4;
const SECTION_REL: u32 = 9;
const SECTION_RELR: u32 = 19;
/// Android's packed forms of REL and RELA, `APS2` followed by SLEB128 groups.
const SECTION_ANDROID_REL: u32 = 0x6000_0001;
const SECTION_ANDROID_RELA: u32 = 0x6000_0002;
/// RELR under the type Android used before the standard one.
const SECTION_ANDROID_RELR: u32 = 0x6fff_ff00;
const R_ARM_RELATIVE: u32 = 23;
const R_AARCH64_RELATIVE: u32 = 1027;

/// Packed group flags, as Android's linker reads them.
const GROUPED_BY_INFO: i64 = 1;
const GROUPED_BY_OFFSET_DELTA: i64 = 2;
const GROUPED_BY_ADDEND: i64 = 4;
const GROUP_HAS_ADDEND: i64 = 8;

/// A word the load address moves: its value, or where the library stores it.
enum Relative {
    Value(u64),
    At(u64),
}

/// The values of every word relocated by the load address.
pub(crate) fn relative_values(image: &ElfImage) -> Result<Vec<u64>> {
    let mut relatives = Vec::new();
    for section in image.sections() {
        let bytes = || image.contents(section);
        match section.kind {
            SECTION_REL => relatives.extend(table(image, bytes()?, false)),
            SECTION_RELA => relatives.extend(table(image, bytes()?, true)),
            SECTION_ANDROID_REL => relatives.extend(packed(image, bytes()?, false)?),
            SECTION_ANDROID_RELA => relatives.extend(packed(image, bytes()?, true)?),
            SECTION_RELR | SECTION_ANDROID_RELR => relatives.extend(relr(image.class, bytes()?)),
            _ => {}
        }
    }
    let width = image.class.word_size();
    relatives
        .into_iter()
        .map(|relative| match relative {
            Relative::Value(value) => Ok(value),
            Relative::At(address) => Ok(image.class.word_at(image.loaded(address, width)?, 0)),
        })
        .collect()
}

/// The words the dynamic linker sets to the address of an imported or exported symbol, with its
/// name, in the relocation tables that are not packed. Calls to imports go through these.
pub(crate) fn symbol_slots(image: &ElfImage) -> Result<Vec<(u64, &[u8])>> {
    let class = image.class;
    let mut slots = Vec::new();
    for section in image.sections() {
        let size = match section.kind {
            SECTION_REL => 2 * class.word_size(),
            SECTION_RELA => 3 * class.word_size(),
            _ => continue,
        };
        for entry in image.contents(section)?.chunks_exact(size) {
            let info = class.word_at(entry, class.word_size());
            let symbol = match image.machine {
                Machine::Arm => info >> 8,
                Machine::Aarch64 => info >> 32,
            };
            if symbol != 0 {
                slots.push((
                    class.word_at(entry, 0),
                    image.symbol_name(section, symbol as usize)?,
                ));
            }
        }
    }
    Ok(slots)
}

/// Whether the relocation type in `info`, its low byte in 32-bit files and its low word in 64-bit
/// ones, adds the load address.
fn is_relative(machine: Machine, info: u64) -> bool {
    match machine {
        Machine::Arm => info as u32 & 0xff == R_ARM_RELATIVE,
        Machine::Aarch64 => info as u32 == R_AARCH64_RELATIVE,
    }
}

/// REL and RELA entries: an offset, an info word and, in RELA, an addend.
fn table(image: &ElfImage, bytes: &[u8], addends: bool) -> impl Iterator<Item = Relative> {
    let (machine, class) = (image.machine, image.class);
    let width = class.word_size();
    let word = move |entry: &[u8], index: usize| class.word_at(entry, index * width);
    bytes
        .chunks_exact(if addends { 3 } else { 2 } * width)
        .filter(move |entry| is_relative(machine, word(entry, 1)))
        .map(move |entry| {
            if addends {
                Relative::Value(word(entry, 2))
            } else {
                Relative::At(word(entry, 0))
            }
        })
}

/// RELR: an even word is a location, and an odd one a bitmap of the words after the last
/// location, bit `n` standing for word `n - 1`.
fn relr(class: Class, bytes: &[u8]) -> Vec<Relative> {
    let width = class.word_size();
    let bits = width as u64 * 8;
    let mut locations = Vec::new();
    let mut next = 0u64;
    for word in bytes.chunks_exact(width) {
        let word = class.word_at(word, 0);
        if word & 1 == 0 {
            locations.push(Relative::At(word));
            next = word + width as u64;
        } else {
            locations.extend(
                (1..bits)
                    .filter(|bit| (word >> bit) & 1 == 1)
                    .map(|bit| Relative::At(next + (bit - 1) * width as u64)),
            );
            next += (bits - 1) * width as u64;
        }
    }
    locations
}

/// Android's packed relocations: a count and a start offset, then groups that share an offset
/// step, an info word, an addend step or several of them. REL relocations carry no addends, so a
/// group of them with one is invalid.
fn packed(image: &ElfImage, bytes: &[u8], addends: bool) -> Result<Vec<Relative>> {
    if !bytes.starts_with(b"APS2") {
        return Err(invalid(0, "packed relocations without the APS2 magic"));
    }
    let mut reader = Reader::new(bytes, 0, 4);
    let count = reader.sleb()?;
    if count > (image.bytes().len() / image.class.word_size()) as i64 {
        return Err(invalid(
            reader.position,
            "more packed relocations than words to relocate",
        ));
    }
    let mut offset = reader.sleb()?;
    let mut info = 0;
    let mut addend = 0i64;
    let mut relatives = Vec::new();
    let mut read = 0;
    while read < count {
        let size = reader.sleb()?;
        if size <= 0 || size > count - read {
            return Err(invalid(
                reader.position,
                "packed relocation group past the relocation count",
            ));
        }
        let flags = reader.sleb()?;
        let has_addend = flags & GROUP_HAS_ADDEND != 0;
        let shares_addend = flags & GROUPED_BY_ADDEND != 0;
        if !addends && (has_addend || shares_addend) {
            return Err(invalid(
                reader.position,
                "addends in packed REL relocations",
            ));
        }
        let delta = if flags & GROUPED_BY_OFFSET_DELTA != 0 {
            Some(reader.sleb()?)
        } else {
            None
        };
        if flags & GROUPED_BY_INFO != 0 {
            info = reader.sleb()?;
        }
        match (has_addend, shares_addend) {
            (true, true) => addend = addend.wrapping_add(reader.sleb()?),
            (true, false) => {}
            (false, _) => addend = 0,
        }
        for _ in 0..size {
            offset = offset.wrapping_add(match delta {
                Some(delta) => delta,
                None => reader.sleb()?,
            });
            if flags & GROUPED_BY_INFO == 0 {
                info = reader.sleb()?;
            }
            if has_addend && !shares_addend {
                addend = addend.wrapping_add(reader.sleb()?);
            }
            if is_relative(image.machine, info as u64) {
                relatives.push(if addends {
                    Relative::Value(addend as u64)
                } else {
                    Relative::At(u64::from(offset as u32))
                });
            }
        }
        read += size;
    }
    Ok(relatives)
}
