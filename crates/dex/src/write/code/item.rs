// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::encoding::leb128::{write_sleb128, write_uleb128};
use crate::error::Result;
use crate::instruction::codec::encode_instructions;
use crate::model::code::CodeItem;
use crate::wire::{RawCodeItemHeader, RawTryItem};
use crate::write::DexWriter;
use crate::write::sink::DexSink;
use zerocopy::IntoBytes;
use zerocopy::little_endian::{U16, U32};

pub(super) fn write_code_item<S: DexSink>(w: &mut DexWriter<S>, code: &CodeItem) -> Result<()> {
    let tries_size = u16::try_from(code.tries.len())
        .map_err(|_| crate::error::invalid("code item", "more than 65535 try ranges"))?;
    let insns = encode_instructions(&code.instructions)?;
    let header = RawCodeItemHeader {
        registers_size: U16::new(code.registers_size),
        ins_size: U16::new(code.ins_size),
        outs_size: U16::new(code.compute_outs_size()),
        tries_size: U16::new(tries_size),
        debug_info_off: U32::ZERO,
        insns_size: U32::new(insns.len() as u32),
    };
    w.write(header.as_bytes());
    #[cfg(target_endian = "little")]
    w.write(insns.as_slice().as_bytes());
    #[cfg(not(target_endian = "little"))]
    for &unit in &insns {
        w.write_u16(unit);
    }

    if !code.tries.is_empty() {
        if !insns.len().is_multiple_of(2) {
            w.write_u16(0);
        }

        let mut handler_buf: Vec<u8> = Vec::new();
        write_uleb128(&mut handler_buf, code.catch_handlers.len() as u32);
        let mut handler_byte_offsets = Vec::new();
        for handler in &code.catch_handlers {
            if handler.typed_catches.is_empty() && handler.catch_all_addr.is_none() {
                return Err(crate::error::invalid(
                    "catch handler",
                    "empty catch handler is invalid in DEX format",
                ));
            }
            handler_byte_offsets.push(handler_buf.len());
            let size = if handler.catch_all_addr.is_some() {
                -(handler.typed_catches.len() as i32)
            } else {
                handler.typed_catches.len() as i32
            };
            write_sleb128(&mut handler_buf, size);
            for tc in &handler.typed_catches {
                write_uleb128(&mut handler_buf, tc.exception_type.0);
                write_uleb128(&mut handler_buf, tc.addr);
            }
            if let Some(addr) = handler.catch_all_addr {
                write_uleb128(&mut handler_buf, addr);
            }
        }

        for t in &code.tries {
            let offset = handler_byte_offsets.get(t.handler_idx).ok_or_else(|| {
                crate::error::invalid("catch handler", "try refers to an absent handler")
            })?;
            let handler_off = u16::try_from(*offset).map_err(|_| {
                crate::error::invalid(
                    "catch handler",
                    "referenced handler offset exceeds 65535 bytes",
                )
            })?;
            let raw = RawTryItem {
                start_addr: U32::new(t.start_addr),
                insn_count: U16::new(t.insn_count),
                handler_off: U16::new(handler_off),
            };
            w.write(raw.as_bytes());
        }

        w.write(&handler_buf);
    }
    Ok(())
}
