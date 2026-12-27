// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::handlers::read_tries_and_handlers;
use crate::error::Result;
use crate::instruction::codec::decode_instructions;
use crate::model::code::CodeItem;
use crate::options::ParseOptions;
use crate::wire::RawCodeItemHeader;
use reseam_bytes::read_ref;

use crate::model::metadata::Metadata;

/// Decodes one `code_item`, including debug info and exception metadata.
pub fn read_code_item(source: &crate::DexBytes, off: u32, opts: ParseOptions) -> Result<CodeItem> {
    let buf = source.as_bytes();
    let base = off as usize;
    let header: &RawCodeItemHeader = read_ref(buf, base, "code item")?;
    let registers_size = header.registers_size.get();
    let ins_size = header.ins_size.get();
    if ins_size > registers_size {
        return Err(crate::error::invalid(
            "code item",
            "incoming words exceed the register frame",
        ));
    }
    let outs_size = header.outs_size.get();
    let tries_size = header.tries_size.get();
    let debug_info_off = header.debug_info_off.get();
    let insns_size = header.insns_size.get() as usize;

    let insns_start = base + size_of::<RawCodeItemHeader>();
    let instructions = decode_instructions(buf, insns_start, insns_size)?;

    let debug_info = (debug_info_off != 0)
        .then(|| Metadata::from_source(source, debug_info_off, opts, opts.debug_info))
        .transpose()?;

    let (tries, catch_handlers) = if tries_size > 0 {
        let mut tries_off = insns_start + insns_size * 2;
        if !insns_size.is_multiple_of(2) {
            tries_off += 2;
        }
        read_tries_and_handlers(buf, tries_off, tries_size, opts)?
    } else {
        (Vec::new(), Vec::new())
    };

    Ok(CodeItem {
        registers_size,
        ins_size,
        outs_size,
        debug_info,
        instructions,
        tries,
        catch_handlers,
    })
}
