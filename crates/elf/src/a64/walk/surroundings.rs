// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The code around a function, and what single stretches of it are.

use std::ops::Range;

use rustc_hash::FxHashSet;

use super::effects::saves_link;
use super::flow::{Flow, flow};
use super::registers::{LINK, Registers};
use super::value::Value;
use crate::a64::NOP;
use crate::data::LoadedData;
use crate::file::ElfImage;

const BTI_C: u32 = 0xd503_245f;
const BTI_JC: u32 = 0xd503_24df;
const PACIASP: u32 = 0xd503_233f;
const PACIBSP: u32 = 0xd503_237f;
/// The longest callee followed as a part of its caller, in instructions.
const LONGEST_FRAGMENT: usize = 32;

/// The code section a function lies in, and what its code may refer to.
#[derive(Clone, Copy)]
pub(super) struct Surroundings<'a> {
    pub(super) image: &'a ElfImage,
    pub(super) data: &'a LoadedData,
    pub(super) code: &'a [u8],
    /// The address of `code`.
    pub(super) start: u64,
    /// Functions found to never return, and words that hold the address of one.
    pub(super) endless: &'a FxHashSet<u64>,
}

impl Surroundings<'_> {
    pub(super) fn instruction(&self, address: u64) -> Option<u32> {
        let at = usize::try_from(address.checked_sub(self.start)?).ok()?;
        let bytes = self.code.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    }

    /// The code at `entry` when it runs straight to its return. Compilers move code that repeats
    /// into such functions, even a part of a prologue or an epilogue, so unlike others they may
    /// leave the stack pointer and any register changed.
    pub(super) fn fragment(&self, entry: u64) -> Option<Range<u64>> {
        (entry..)
            .step_by(4)
            .take(LONGEST_FRAGMENT)
            .find_map(|pc| match flow(self.instruction(pc)?, pc) {
                Flow::Next => None,
                Flow::Return(register) if usize::from(register) == LINK => Some(Some(entry..pc)),
                _ => Some(None),
            })
            .flatten()
    }

    /// The instruction a linker moved away from `pc` to keep clear of a processor erratum, when
    /// the branch there leads to it. Another branch follows it back.
    pub(super) fn detour(&self, pc: u64, target: u64) -> Option<u32> {
        let moved = self.instruction(target)?;
        let back = flow(self.instruction(target + 4)?, target + 4);
        (flow(moved, target) == Flow::Next && back == Flow::Branch(pc + 4)).then_some(moved)
    }

    /// Whether the code at `entry` runs straight to where it leaves, taking down the frame that
    /// `registers` have, as the shared end of several epilogues does.
    pub(super) fn ends_frame(&self, entry: u64, mut registers: Registers) -> bool {
        for pc in (entry..).step_by(4).take(LONGEST_FRAGMENT) {
            let Some(instruction) = self.instruction(pc) else {
                return false;
            };
            match flow(instruction, pc) {
                Flow::Next => {
                    registers.apply(instruction, pc);
                }
                Flow::Return(_) | Flow::Branch(_) => return !registers.has_frame(),
                _ => return false,
            }
        }
        false
    }

    /// Whether the code at `address` starts with a landing pad.
    pub(super) fn starts_function(&self, address: u64) -> bool {
        matches!(
            self.instruction(address),
            Some(BTI_C | BTI_JC | PACIASP | PACIBSP)
        )
    }

    /// Whether `range` holds anything but padding.
    pub(super) fn holds_code(&self, range: Range<u64>) -> bool {
        range.step_by(4).any(|address| {
            self.instruction(address)
                .is_some_and(|word| word != NOP && flow(word, address) != Flow::Stop)
        })
    }
}

/// Whether only another function's prologue has `instruction` where the link register holds the
/// return address of a call: a landing pad for calls, or a save of that register. A function
/// saves its own return address before it makes a call.
pub(super) fn enters_function(instruction: u32, registers: &Registers) -> bool {
    instruction == BTI_C
        || registers.get(LINK as u8) == Value::Returned
            && (matches!(instruction, PACIASP | PACIBSP) || saves_link(instruction))
}
