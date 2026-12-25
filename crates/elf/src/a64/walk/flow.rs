// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Where execution goes after an AArch64 instruction.

use crate::a64::branch::conditional_target;
use crate::a64::decode::sign_extend;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Flow {
    Next,
    Branch(u64),
    Conditional(u64),
    Call(u64),
    /// A call to the address in a register.
    IndirectCall(u8),
    /// A jump to the address in a register.
    Jump(u8),
    /// A return to the address in a register.
    Return(u8),
    /// A trap, or an encoding that is not an instruction.
    Stop,
}

pub(super) fn flow(instruction: u32, pc: u64) -> Flow {
    if let Some(target) = conditional_target(instruction, pc) {
        return Flow::Conditional(target);
    }
    let register = ((instruction >> 5) & 0x1f) as u8;
    match instruction >> 26 {
        0b00_0101 => return Flow::Branch(immediate_target(instruction, pc)),
        0b10_0101 => return Flow::Call(immediate_target(instruction, pc)),
        _ => {}
    }
    // Branches to a register. Their pointer-authenticating forms set bit 24.
    if instruction >> 25 == 0b110_1011 {
        return match (instruction >> 21) & 0x7 {
            0b000 => Flow::Jump(register),
            0b001 => Flow::IndirectCall(register),
            0b010 => Flow::Return(if instruction >> 24 & 1 == 1 {
                30
            } else {
                register
            }),
            _ => Flow::Stop,
        };
    }
    // `brk` and `hlt`; `udf` leaves the top half clear.
    if matches!(instruction & 0xffe0_001f, 0xd420_0000 | 0xd440_0000) || instruction >> 16 == 0 {
        return Flow::Stop;
    }
    Flow::Next
}

fn immediate_target(instruction: u32, pc: u64) -> u64 {
    let words = sign_extend(u64::from(instruction & 0x03ff_ffff), 26);
    pc.wrapping_add_signed(words << 2)
}
