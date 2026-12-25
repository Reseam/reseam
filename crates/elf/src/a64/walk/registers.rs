// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the registers hold along a path through a function: addresses, the stack pointer relative
//! to the function's entry, the return address, and the indices and entries of jump tables.

use super::comparison::Comparison;
use super::derive::derived;
use super::effects::{loaded_second, writeback, writes_stack};
use super::value::{Computed, Value};
use crate::a64::decode::{Address, Clobber, clobbers, decode};

pub(super) const STACK: usize = 31;
pub(super) const LINK: usize = 30;

#[derive(Debug, Clone)]
pub(super) struct Registers {
    values: [Value; 32],
    unknowns: u32,
    /// The last comparison of an unknown value, while the flags hold it.
    comparison: Option<Comparison>,
}

impl Registers {
    /// What a function's registers hold when it is entered.
    pub(super) fn entered() -> Self {
        let mut values = std::array::from_fn(|index| Value::Unknown(index as u32));
        values[STACK] = Value::Stack(0);
        values[LINK] = Value::Return { restored: false };
        Self {
            values,
            unknowns: 32,
            comparison: None,
        }
    }

    pub(super) fn get(&self, register: u8) -> Value {
        self.values[usize::from(register)]
    }

    pub(super) fn comparison(&self) -> Option<Comparison> {
        self.comparison
    }

    /// How far the stack pointer is from its value at the entry, when known.
    pub(super) fn stack(&self) -> Option<i64> {
        match self.values[STACK] {
            Value::Stack(offset) => Some(offset),
            _ => None,
        }
    }

    /// Whether the function could leave for good here: the link register holds its return address,
    /// and its frame is gone or about to go in the shared end of an epilogue.
    pub(super) fn can_leave(&self) -> bool {
        match self.values[LINK] {
            Value::Returned => false,
            Value::Return { restored: true } => true,
            _ => !self.has_frame(),
        }
    }

    pub(super) fn has_frame(&self) -> bool {
        self.stack().is_some_and(|offset| offset != 0)
    }

    fn unknown(&mut self) -> Value {
        self.unknowns += 1;
        Value::Unknown(self.unknowns)
    }

    fn forget(&mut self, register: usize) {
        self.values[register] = self.unknown();
    }

    /// Forgets what a procedure call may overwrite, x0-x18 and the flags. The link register then
    /// holds the call's return address.
    pub(super) fn call(&mut self) {
        for register in 0..=18 {
            self.forget(register);
        }
        self.link();
        self.comparison = None;
    }

    /// What a call instruction itself does.
    pub(super) fn link(&mut self) {
        self.values[LINK] = Value::Returned;
    }

    /// Applies an instruction that is no call, returning the address it computes, if any.
    pub(super) fn apply(&mut self, instruction: u32, pc: u64) -> Option<Computed> {
        let target = (instruction & 0x1f) as usize;
        match decode(instruction, pc) {
            Some(Address::Load { value, .. }) => {
                self.set(target, Value::Address(value));
                return Some(Computed::Label(value));
            }
            Some(Address::Add { base, offset, .. }) => {
                let value = self.offset(base, offset as i64);
                self.values[target] = value;
                return match value {
                    Value::Address(address) => Some(Computed::Pointer(address)),
                    _ => None,
                };
            }
            Some(Address::Read { base, offset }) => {
                let address = match self.get(base) {
                    Value::Address(address) => Some(address.wrapping_add(offset)),
                    _ => None,
                };
                self.write(instruction);
                if instruction & 0xffc0_0000 == 0xf940_0000 && target != LINK {
                    self.set(target, Value::Loaded(address));
                }
                return address.map(Computed::Read);
            }
            None => {}
        }
        if instruction & 0xff80_0000 == 0xd100_0000 {
            let shift = if instruction >> 22 & 1 == 1 { 12 } else { 0 };
            let offset = i64::from((instruction >> 10) & 0xfff) << shift;
            self.values[target] = self.offset((instruction >> 5 & 0x1f) as u8, -offset);
            return None;
        }
        let compared = self.get((instruction >> 5 & 0x1f) as u8);
        let value = derived(instruction, self);
        self.comparison = Comparison::after(instruction, self.comparison, compared);
        match value {
            Some(value) => self.set(target, value),
            None => self.write(instruction),
        }
        None
    }

    /// The value of a register plus a constant.
    fn offset(&mut self, base: u8, offset: i64) -> Value {
        match self.get(base) {
            Value::Address(address) => Value::Address(address.wrapping_add_signed(offset)),
            Value::Stack(at) => Value::Stack(at.wrapping_add(offset)),
            value if offset == 0 => value,
            _ => self.unknown(),
        }
    }

    /// Register 31 is the zero register here, which keeps nothing.
    fn set(&mut self, register: usize, value: Value) {
        if register != STACK {
            self.values[register] = value;
        }
    }

    /// Splits the state at a conditional branch into where it jumps and where it falls through,
    /// each knowing what the last comparison then tells.
    pub(super) fn branched(&self, instruction: u32) -> (Self, Self) {
        let (mut taken, mut fallen) = (self.clone(), self.clone());
        if instruction >> 24 == 0x54
            && let Some(comparison) = self.comparison
        {
            let (when_true, when_false) = comparison.below(instruction & 0xf);
            taken.bound(comparison.number, when_true);
            fallen.bound(comparison.number, when_false);
        }
        (taken, fallen)
    }

    fn bound(&mut self, number: u32, count: Option<u64>) {
        let Some(count) = count else {
            return;
        };
        for value in &mut self.values {
            if *value == Value::Unknown(number) {
                *value = Value::Index { count };
            }
        }
    }

    /// Forgets the registers `instruction` writes. A load of the link register restores the
    /// return address, which is the only thing functions keep there.
    fn write(&mut self, instruction: u32) {
        if let Some((base, step)) = writeback(instruction) {
            self.values[base] = match step {
                Some(step) => self.offset(base as u8, step),
                None => self.unknown(),
            };
        }
        if writes_stack(instruction) {
            self.forget(STACK);
        }
        if let Clobber::Register(register) = clobbers(instruction) {
            self.load_or_forget(instruction, usize::from(register));
        }
        if let Some(second) = loaded_second(instruction) {
            self.load_or_forget(instruction, second);
        }
    }

    fn load_or_forget(&mut self, instruction: u32, register: usize) {
        let load = matches!(instruction >> 25 & 0xf, 0b0100 | 0b0110 | 0b1100 | 0b1110);
        let value = if load && register == LINK {
            Value::Return { restored: true }
        } else {
            self.unknown()
        };
        self.set(register, value);
    }
}
