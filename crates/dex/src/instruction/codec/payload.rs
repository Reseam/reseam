// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The switch and array-data payloads that a nop opcode unit introduces.

use crate::error::{Result, invalid, malformed};
use crate::instruction::opcodes::{
    FILL_ARRAY_DATA_PAYLOAD, PACKED_SWITCH_PAYLOAD, SPARSE_SWITCH_PAYLOAD,
};
use crate::instruction::{FillArrayPayloadData, Instruction, PackedSwitchData, SparseSwitchData};
use crate::wire::{RawFillArrayHeader, RawPackedSwitchHeader};
use reseam_bytes::{read_ref, require_len, slice_at, u16_at};
use zerocopy::little_endian::I32;

/// The payload whose identifier starts at byte `at`, or `None` when the unit
/// there identifies no payload.
pub(super) fn decode(buf: &[u8], at: usize) -> Result<Option<Instruction>> {
    let size = || usize::from(u16_at(buf, at + 2));
    Ok(Some(match u16_at(buf, at) {
        PACKED_SWITCH_PAYLOAD => {
            let header: &RawPackedSwitchHeader = read_ref(buf, at, "packed-switch payload")?;
            let count = usize::from(header.size.get());
            let targets_off = at + size_of::<RawPackedSwitchHeader>();
            crate::error::require_array(
                buf,
                targets_off,
                count,
                size_of::<I32>(),
                "packed-switch payload",
            )?;
            Instruction::PackedSwitchPayload(Box::new(PackedSwitchData {
                first_key: header.first_key.get(),
                targets: slice_at::<I32>(buf, targets_off, count)
                    .iter()
                    .copied()
                    .map(I32::get)
                    .collect(),
            }))
        }
        SPARSE_SWITCH_PAYLOAD => {
            let count = size();
            let keys_off = at + 4;
            let targets_off = keys_off + count * size_of::<I32>();
            require_len(buf, at, 4 + count * 8, "sparse-switch payload")?;
            let keys = slice_at::<I32>(buf, keys_off, count);
            let targets = slice_at::<I32>(buf, targets_off, count);
            Instruction::SparseSwitchPayload(Box::new(SparseSwitchData {
                keys_and_targets: keys
                    .iter()
                    .zip(targets)
                    .map(|(k, t)| (k.get(), t.get()))
                    .collect(),
            }))
        }
        FILL_ARRAY_DATA_PAYLOAD => {
            let header: &RawFillArrayHeader = read_ref(buf, at, "fill-array-data payload")?;
            let element_width = header.element_width.get();
            let bytes = (header.size.get() as usize)
                .checked_mul(usize::from(element_width))
                .ok_or_else(|| {
                    malformed("fill-array-data payload", at, "payload size overflowed")
                })?;
            let data_off = at + size_of::<RawFillArrayHeader>();
            require_len(buf, data_off, bytes, "fill-array-data payload")?;
            Instruction::FillArrayDataPayload(Box::new(FillArrayPayloadData {
                element_width,
                data: buf[data_off..data_off + bytes].to_vec(),
            }))
        }
        _ => return Ok(None),
    }))
}

pub(super) fn encode(code: &mut Vec<u16>, insn: &Instruction) -> Result<()> {
    match insn {
        Instruction::PackedSwitchPayload(payload) => {
            let size = u16::try_from(payload.targets.len())
                .map_err(|_| invalid("packed-switch payload", "too many targets"))?;
            code.extend([PACKED_SWITCH_PAYLOAD, size]);
            code.extend(split32(payload.first_key as u32));
            code.extend(
                payload
                    .targets
                    .iter()
                    .flat_map(|&target| split32(target as u32)),
            );
        }
        Instruction::SparseSwitchPayload(payload) => {
            let pairs = &payload.keys_and_targets;
            let size = u16::try_from(pairs.len())
                .map_err(|_| invalid("sparse-switch payload", "too many keys"))?;
            code.extend([SPARSE_SWITCH_PAYLOAD, size]);
            code.extend(pairs.iter().flat_map(|&(key, _)| split32(key as u32)));
            code.extend(pairs.iter().flat_map(|&(_, target)| split32(target as u32)));
        }
        Instruction::FillArrayDataPayload(payload) => {
            let width = usize::from(payload.element_width);
            if width == 0 || !payload.data.len().is_multiple_of(width) {
                return Err(invalid(
                    "fill-array payload",
                    "data must contain complete elements with nonzero width",
                ));
            }
            let count = u32::try_from(payload.data.len() / width)
                .map_err(|_| invalid("fill-array payload", "element count exceeds u32"))?;
            code.extend([FILL_ARRAY_DATA_PAYLOAD, payload.element_width]);
            code.extend(split32(count));
            let (pairs, tail) = payload.data.as_chunks::<2>();
            code.extend(pairs.iter().map(|&pair| u16::from_le_bytes(pair)));
            code.extend(tail.iter().map(|&last| u16::from(last)));
        }
        _ => return Err(invalid("instruction encoding", "expected a payload")),
    }
    Ok(())
}

/// A 32-bit value as its low code unit, then its high one.
pub(super) fn split32(value: u32) -> [u16; 2] {
    [value as u16, (value >> 16) as u16]
}
