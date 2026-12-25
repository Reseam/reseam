// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The values that instructions make of those in other registers.

use super::jump_table::{shifted_entry, table_load};
use super::registers::Registers;
use super::value::Value;

/// The value of the instructions that copy a register, bound it, load a jump table's entry or add
/// the address its entries are relative to.
pub(super) fn derived(instruction: u32, registers: &Registers) -> Option<Value> {
    let source = (instruction >> 16 & 0x1f) as u8;
    let base = (instruction >> 5 & 0x1f) as u8;
    // `mov` between registers.
    if instruction & 0x7fe0_ffe0 == 0x2a00_03e0 && source != 31 {
        return Some(registers.get(source));
    }
    // `movz`.
    if instruction & 0x7f80_0000 == 0x5280_0000 {
        let constant = u64::from(instruction >> 5 & 0xffff);
        return Some(Value::Constant(
            constant << (16 * (instruction >> 21 & 0x3)),
        ));
    }
    // `csel`.
    if instruction & 0x7fe0_0c00 == 0x1a80_0000 {
        let condition = instruction >> 12 & 0xf;
        let (first, second) = (registers.get(base), registers.get(source));
        let count = registers
            .comparison()?
            .selected_below(condition, first, second)?;
        return Some(Value::Index { count });
    }
    // `and` with the low 32 bits, which widens a number as a 32-bit `mov` does.
    if instruction & 0xffff_fc00 == 0x9240_7c00 {
        return Some(registers.get(base));
    }
    if let Some(load) = table_load(instruction) {
        return match (registers.get(base), registers.get(source)) {
            (Value::Address(table), Value::Index { count }) => {
                Some(Value::Entry(load.entry(table, count)))
            }
            _ => None,
        };
    }
    let shifted = shifted_entry(instruction)?;
    match (registers.get(base), registers.get(source)) {
        (Value::Address(base), Value::Entry(entry)) => {
            Some(Value::Table(shifted.table(base, entry)))
        }
        (Value::Entry(entry), Value::Address(base)) if shifted.is_plain() => {
            Some(Value::Table(shifted.table(base, entry)))
        }
        _ => None,
    }
}
