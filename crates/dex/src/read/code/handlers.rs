// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::encoding::leb128::{read_sleb128, read_uleb128};
use crate::error::{Result, invalid_offset};
use crate::model::TypeIdx;
use crate::model::code::{CatchHandler, TryItem, TypedCatch};
use crate::options::ParseOptions;
use crate::wire::RawTryItem;
use reseam_bytes::{require_len, slice_at};

pub(crate) enum HandlerEvent {
    Count(u32),
    Handler { offset: usize, size: i32 },
    Typed(TypedCatch),
    CatchAll(u32),
}

pub(crate) fn walk_handler_list(
    buf: &[u8],
    list_off: usize,
    opts: ParseOptions,
    mut visit: impl FnMut(HandlerEvent) -> Result<()>,
) -> Result<usize> {
    let (count, size) = read_uleb128(buf, list_off, opts)?;
    visit(HandlerEvent::Count(count))?;
    let mut pos = list_off + size;
    for _ in 0..count {
        let offset = pos - list_off;
        let (size, consumed) = read_sleb128(buf, pos, opts)?;
        pos += consumed;
        visit(HandlerEvent::Handler { offset, size })?;
        for _ in 0..size.unsigned_abs() {
            let (type_idx, consumed) = read_uleb128(buf, pos, opts)?;
            pos += consumed;
            let (addr, consumed) = read_uleb128(buf, pos, opts)?;
            pos += consumed;
            visit(HandlerEvent::Typed(TypedCatch {
                exception_type: TypeIdx(type_idx),
                addr,
            }))?;
        }
        if size <= 0 {
            let (addr, consumed) = read_uleb128(buf, pos, opts)?;
            pos += consumed;
            visit(HandlerEvent::CatchAll(addr))?;
        }
    }
    Ok(pos)
}

pub(crate) fn handler_index(offsets: &[usize], offset: usize) -> Result<usize> {
    offsets
        .binary_search(&offset)
        .map_err(|_| invalid_offset("catch handler", offset as u32, 0))
}

pub fn read_tries_and_handlers(
    buf: &[u8],
    tries_off: usize,
    tries_size: u16,
    opts: ParseOptions,
) -> Result<(Vec<TryItem>, Vec<CatchHandler>)> {
    require_len(buf, tries_off, usize::from(tries_size) * 8, "try items")?;
    let list_off = tries_off + usize::from(tries_size) * 8;
    let mut offsets = Vec::new();
    let mut handlers: Vec<CatchHandler> = Vec::new();
    walk_handler_list(buf, list_off, opts, |event| {
        match event {
            HandlerEvent::Count(_) => {}
            HandlerEvent::Handler { offset, .. } => {
                offsets.push(offset);
                handlers.push(CatchHandler {
                    typed_catches: Vec::new(),
                    catch_all_addr: None,
                });
            }
            HandlerEvent::Typed(catch) => handlers
                .last_mut()
                .expect("typed catches follow a handler header")
                .typed_catches
                .push(catch),
            HandlerEvent::CatchAll(addr) => {
                handlers
                    .last_mut()
                    .expect("catch-all follows a handler header")
                    .catch_all_addr = Some(addr);
            }
        }
        Ok(())
    })?;
    let tries = slice_at::<RawTryItem>(buf, tries_off, usize::from(tries_size))
        .iter()
        .map(|raw| {
            Ok(TryItem {
                start_addr: raw.start_addr.get(),
                insn_count: raw.insn_count.get(),
                handler_idx: handler_index(&offsets, usize::from(raw.handler_off.get()))?,
            })
        })
        .collect::<Result<_>>()?;
    Ok((tries, handlers))
}
