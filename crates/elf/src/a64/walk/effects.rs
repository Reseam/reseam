// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What an instruction does to the registers and flags that the walk follows and
//! [`crate::a64::decode`] leaves out.

use super::registers::{LINK, STACK};
use crate::a64::decode::sign_extend;

/// Whether `instruction` sets the condition flags: additions and subtractions, `ands`, and the
/// comparisons made only when a condition holds or of floating-point numbers.
pub(super) fn sets_flags(instruction: u32) -> bool {
    matches!(instruction >> 24 & 0x3f, 0x2b | 0x31 | 0x3a)
        || instruction & 0x7f80_0000 == 0x7200_0000
        || instruction & 0x7f00_0000 == 0x6a00_0000
        || instruction & 0x5f20_3c00 == 0x1e20_2000
        || instruction & 0x5f20_0c00 == 0x1e20_0400
}

/// The base register a load or store writes back, and the constant it adds when it is one.
pub(super) fn writeback(instruction: u32) -> Option<(usize, Option<i64>)> {
    let base = (instruction >> 5 & 0x1f) as usize;
    // Pairs, before or after the access.
    if instruction & 0x3a80_0000 == 0x2880_0000 {
        let vector = instruction >> 26 & 1 == 1;
        let scale = match (vector, instruction >> 30) {
            (true, size) => 2 + size,
            (false, size) => 2 + (size >> 1),
        };
        let step = sign_extend(u64::from(instruction >> 15 & 0x7f), 7) << scale;
        return Some((base, Some(step)));
    }
    // Single registers, before or after the access.
    if instruction & 0x3b20_0400 == 0x3800_0400 {
        let step = sign_extend(u64::from(instruction >> 12 & 0x1ff), 9);
        return Some((base, Some(step)));
    }
    // Structures of vectors, by a register or their size.
    (instruction & 0xbe80_0000 == 0x0c80_0000).then_some((base, None))
}

/// Whether `instruction` stores the link register, alone or in a pair, on the stack.
pub(super) fn saves_link(instruction: u32) -> bool {
    let is = |low: u32| (instruction >> low & 0x1f) as usize;
    let on_stack = is(5) == STACK;
    let pair = instruction & 0xfe40_0000 == 0xa800_0000 && (is(0) == LINK || is(10) == LINK);
    let single =
        instruction & 0xffc0_0000 == 0xf900_0000 || instruction & 0xffe0_0400 == 0xf800_0400;
    on_stack && (pair || single && is(0) == LINK)
}

/// Whether `instruction` computes the stack pointer other than by adding a constant: with a mask,
/// as alignment does, or a register, as a variable-length array does.
pub(super) fn writes_stack(instruction: u32) -> bool {
    let masks = instruction & 0x1f80_0000 == 0x1200_0000 && instruction >> 29 & 0x3 != 0b11;
    let adds = instruction & 0x3fe0_0000 == 0x0b20_0000;
    instruction & 0x1f == 31 && (masks || adds)
}

/// The second general register a pair load writes.
pub(super) fn loaded_second(instruction: u32) -> Option<usize> {
    (instruction & 0x3e40_0000 == 0x2840_0000).then_some((instruction >> 10 & 0x1f) as usize)
}
