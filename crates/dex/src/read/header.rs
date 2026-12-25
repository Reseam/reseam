// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::error::{
    Result, checksum_mismatch, invalid, invalid_magic, signature_mismatch, unsupported,
};
use crate::model::header::{DexHeader, DexVersion};
use crate::options::ParseOptions;
use crate::wire::{RawContainerHeaderTail, RawDexHeader};
use reseam_bytes::{read_ref, require_len};

pub fn read_header_at(buf: &[u8], header_off: usize, opts: ParseOptions) -> Result<DexHeader> {
    let raw: &RawDexHeader = read_ref(buf, header_off, "dex header")?;

    let version = DexVersion::from_magic(raw.magic).ok_or_else(|| {
        if &raw.magic[..4] == b"cdex" {
            unsupported("dex version", "Compact DEX (CDEX) is not supported")
        } else {
            invalid_magic(raw.magic)
        }
    })?;

    let expected_header_size = version.header_size();
    require_len(buf, header_off, expected_header_size as usize, "dex header")?;

    let checksum = raw.checksum.get();
    let signature = raw.signature;
    let file_size = raw.file_size.get();
    let header_size = raw.header_size.get();
    let endian_tag = raw.endian_tag.get();

    if header_size != expected_header_size {
        return Err(invalid(
            "dex header",
            format!(
                "invalid header size: expected {expected_header_size:#x}, got {header_size:#x}"
            ),
        ));
    }
    if file_size < header_size {
        return Err(invalid(
            "dex header",
            format!("file size {file_size:#x} is smaller than header size {header_size:#x}"),
        ));
    }
    if endian_tag != 0x1234_5678 {
        return Err(invalid(
            "dex header",
            format!("invalid endian tag: expected 0x1234_5678, got {endian_tag:#010x}"),
        ));
    }

    let (container_size, header_offset) = if version.is_container_format() {
        let tail: &RawContainerHeaderTail =
            read_ref(buf, header_off + size_of::<RawDexHeader>(), "dex header")?;
        let cs = tail.container_size.get();
        let ho = tail.header_offset.get();
        if ho as usize != header_off {
            return Err(invalid(
                "dex header",
                format!(
                    "header_offset mismatch: field says {ho:#x}, actual position is {header_off:#x}"
                ),
            ));
        }
        (cs, ho)
    } else {
        (file_size, header_off as u32)
    };

    let logical_end = header_off
        .checked_add(file_size as usize)
        .filter(|&end| end <= buf.len())
        .ok_or(reseam_bytes::Truncated {
            section: "dex file",
            offset: header_off,
            needed: file_size as usize,
            available: buf.len() - header_off,
        })?;

    if version.is_container_format()
        && (container_size as usize > buf.len() || logical_end > container_size as usize)
    {
        return Err(invalid(
            "dex container",
            "logical member exceeds declared container span",
        ));
    }
    let link_size = raw.link_size.get();
    let link_off = raw.link_off.get();
    if link_size != 0 {
        require_len(
            &buf[..container_size as usize],
            link_off as usize,
            link_size as usize,
            "link data",
        )?;
    }
    verify_integrity(buf, header_off, logical_end, checksum, &signature, opts)?;

    Ok(to_header(raw, version, container_size, header_offset))
}

fn to_header(
    raw: &RawDexHeader,
    version: DexVersion,
    container_size: u32,
    header_offset: u32,
) -> DexHeader {
    DexHeader {
        version,
        checksum: raw.checksum.get(),
        signature: raw.signature,
        file_size: raw.file_size.get(),
        link_size: raw.link_size.get(),
        link_off: raw.link_off.get(),
        map_off: raw.map_off.get(),
        string_ids_size: raw.string_ids_size.get(),
        string_ids_off: raw.string_ids_off.get(),
        type_ids_size: raw.type_ids_size.get(),
        type_ids_off: raw.type_ids_off.get(),
        proto_ids_size: raw.proto_ids_size.get(),
        proto_ids_off: raw.proto_ids_off.get(),
        field_ids_size: raw.field_ids_size.get(),
        field_ids_off: raw.field_ids_off.get(),
        method_ids_size: raw.method_ids_size.get(),
        method_ids_off: raw.method_ids_off.get(),
        class_defs_size: raw.class_defs_size.get(),
        class_defs_off: raw.class_defs_off.get(),
        data_size: raw.data_size.get(),
        data_off: raw.data_off.get(),
        container_size,
        header_offset,
    }
}

fn verify_integrity(
    buf: &[u8],
    header_off: usize,
    logical_end: usize,
    checksum: u32,
    signature: &[u8; 20],
    opts: ParseOptions,
) -> Result<()> {
    if !(opts.checksum == crate::options::Verification::Skip) {
        let computed = zlib_rs::adler32::adler32(1, &buf[header_off + 12..logical_end]);
        if computed != checksum {
            return Err(checksum_mismatch(checksum, computed));
        }
    }

    if !(opts.signature == crate::options::Verification::Skip) {
        let computed = <sha1::Sha1 as sha1::Digest>::digest(&buf[header_off + 32..logical_end]);
        if computed.as_slice() != signature.as_slice() {
            return Err(signature_mismatch());
        }
    }

    Ok(())
}
