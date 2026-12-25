// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::jump_table::{Entry, JumpTable};

/// What a register holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Value {
    /// An unknown value. Registers holding the same one share its number.
    Unknown(u32),
    Constant(u64),
    /// An unknown value below `count`.
    Index {
        count: u64,
    },
    Address(u64),
    /// The stack pointer at the function's entry plus an offset.
    Stack(i64),
    /// The function's return address, from the call that entered it or loaded back.
    Return {
        restored: bool,
    },
    /// The return address of a call the function made.
    Returned,
    /// The word stored at an address, when the address is known.
    Loaded(Option<u64>),
    Entry(Entry),
    Table(JumpTable),
}

/// An address an instruction computes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Computed {
    /// The address of data or a function, from a page and an offset in it.
    Pointer(u64),
    /// An address relative to the instruction, which is data or, mostly, a label.
    Label(u64),
    /// An address the instruction loads from.
    Read(u64),
}
