// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use reseam_bytes::{read_ref, require_len};
use std::ops::Range;
use zerocopy::little_endian::{U16, U32};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::error::{Result, malformed};

pub(crate) const HEADER_LEN: usize = 8;

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawChunkHeader {
    pub kind: U16,
    pub header_size: U16,
    pub size: U32,
}

const _: () = {
    assert!(size_of::<RawChunkHeader>() == HEADER_LEN);
};

pub(crate) struct Chunk {
    pub kind: u16,
    pub header_size: usize,
    pub range: Range<usize>,
}

pub(crate) fn chunks(buf: &[u8], range: Range<usize>, section: &'static str) -> Result<Vec<Chunk>> {
    if range.start > range.end || range.end > buf.len() {
        return Err(malformed(
            section,
            range.start,
            "chunk container extends past input",
        ));
    }
    let mut out = Vec::new();
    let mut pos = range.start;
    while range.end - pos >= HEADER_LEN {
        let header: &RawChunkHeader = read_ref(buf, pos, section)?;
        let kind = header.kind.get();
        let header_size = header.header_size.get() as usize;
        let size = header.size.get() as usize;
        let Some(end) = pos.checked_add(size).filter(|&end| {
            end <= range.end
                && size >= HEADER_LEN
                && header_size >= HEADER_LEN
                && header_size <= size
        }) else {
            return Err(malformed(section, pos, "chunk extends past its container"));
        };
        out.push(Chunk {
            kind,
            header_size,
            range: pos..end,
        });
        pos = end;
    }
    Ok(out)
}

pub(crate) fn chunk_end(buf: &[u8], offset: usize) -> Result<usize> {
    require_len(buf, offset, HEADER_LEN, "chunk header")?;
    let header: &RawChunkHeader = read_ref(buf, offset, "chunk header")?;
    let size = header.size.get() as usize;
    let Some(end) = offset
        .checked_add(size)
        .filter(|&end| end <= buf.len() && size >= HEADER_LEN)
    else {
        return Err(malformed(
            "chunk header",
            offset,
            "chunk extends past its container",
        ));
    };
    Ok(end)
}

pub(crate) fn write_header(out: &mut Vec<u8>, kind: u16, header_size: u16, size: usize) {
    let header = RawChunkHeader {
        kind: U16::new(kind),
        header_size: U16::new(header_size),
        size: U32::new(size as u32),
    };
    out.extend_from_slice(header.as_bytes());
}
