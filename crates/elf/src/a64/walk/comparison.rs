// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the last comparison with a constant tells of the value it compared.

use super::effects::sets_flags;
use super::value::Value;

/// A comparison of an unknown value with a constant, as the flags hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Comparison {
    /// The number of the unknown value.
    pub(super) number: u32,
    constant: u64,
}

impl Comparison {
    /// The comparison the flags hold after `instruction`, `held` being the one before it and
    /// `compared` the value of the register it would compare.
    pub(super) fn after(instruction: u32, held: Option<Self>, compared: Value) -> Option<Self> {
        if instruction & 0x7fc0_001f == 0x7100_001f {
            return match compared {
                Value::Unknown(number) => Some(Self {
                    number,
                    constant: u64::from((instruction >> 10) & 0xfff),
                }),
                _ => None,
            };
        }
        held.filter(|_| !sets_flags(instruction))
    }

    /// The numbers the compared value is below when `condition` holds and when it does not.
    pub(super) fn below(self, condition: u32) -> (Option<u64>, Option<u64>) {
        match condition {
            0x2 => (None, Some(self.constant)),
            0x3 => (Some(self.constant), None),
            0x8 => (None, Some(self.constant + 1)),
            0x9 => (Some(self.constant + 1), None),
            _ => (None, None),
        }
    }

    /// The number the result of `csel` between `first` and `second` is below: the compared value
    /// where the condition bounds it, and a constant otherwise.
    pub(super) fn selected_below(self, condition: u32, first: Value, second: Value) -> Option<u64> {
        let (when_true, when_false) = self.below(condition);
        let below = |value, bound| match value {
            Value::Unknown(number) if number == self.number => bound,
            Value::Constant(constant) => constant.checked_add(1),
            Value::Index { count } => Some(count),
            _ => None,
        };
        Some(below(first, when_true)?.max(below(second, when_false)?))
    }
}
