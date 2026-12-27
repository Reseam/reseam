// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::plan::WritePlan;
use crate::error::Result;
use crate::model::Pool;
use crate::model::class::NO_INDEX;
use crate::wire::{RawClassDefItem, RawContainerHeaderTail, RawDexHeader, RawProtoId};
use sha1::Digest;
use zerocopy::IntoBytes;
use zerocopy::little_endian::U32;
use zlib_rs::adler32::{adler32, adler32_combine};

use super::sink::DexSink;
use super::{DexWriter, MemberSpan};

#[derive(Clone, Copy)]
pub(super) struct IdOffsets {
    pub strings: u32,
    pub types: u32,
    pub prototypes: u32,
    pub fields: u32,
    pub methods: u32,
    pub classes: u32,
    pub call_sites: Option<u32>,
}

#[derive(Clone, Copy)]
pub(super) struct DataOffsets<'a> {
    pub start: u32,
    pub map: u32,
    pub annotations: &'a [u32],
    pub prototype_parameters: &'a [u32],
    pub interfaces: &'a [u32],
    pub static_values: &'a [u32],
    pub call_sites: &'a [u32],
}

pub(super) fn finalize<S: DexSink>(
    w: &mut DexWriter<S>,
    plan: &WritePlan<'_>,
    ids: IdOffsets,
    data: DataOffsets<'_>,
) {
    for i in 0..w.string_data_offsets.len() {
        w.patch_u32(ids.strings as usize + i * 4, w.string_data_offsets[i]);
    }
    for (i, proto) in plan.prototypes().enumerate() {
        let base = ids.prototypes as usize + i * size_of::<RawProtoId>();
        let raw = RawProtoId {
            shorty_idx: U32::new(proto.shorty.0),
            return_type_idx: U32::new(proto.return_type.0),
            parameters_off: U32::new(data.prototype_parameters[i]),
        };
        w.patch(base, raw.as_bytes());
    }
    for i in 0..plan.classes.len() {
        let class = plan.class_header(i);
        let base = ids.classes as usize + i * size_of::<RawClassDefItem>();
        let raw = RawClassDefItem {
            class_type: U32::new(class.class_type.0),
            access_flags: U32::new(class.access_flags.bits()),
            superclass: U32::new(class.superclass.map_or(NO_INDEX, |t| t.0)),
            interfaces_off: U32::new(data.interfaces[i]),
            source_file: U32::new(class.source_file.map_or(NO_INDEX, |s| s.0)),
            annotations_off: U32::new(data.annotations[i]),
            class_data_off: U32::new(w.class_data_offsets[i]),
            static_values_off: U32::new(data.static_values[i]),
        };
        w.patch(base, raw.as_bytes());
    }
    if let Some(off) = ids.call_sites {
        for (index, &data_off) in data.call_sites.iter().enumerate() {
            w.patch_u32(off as usize + index * 4, data_off);
        }
    }
    write_header(w, plan, &ids, &data);
}

fn section_pair(count: usize, offset: u32) -> (U32, U32) {
    (
        U32::new(count as u32),
        U32::new(if count == 0 { 0 } else { offset }),
    )
}

fn write_header<S: DexSink>(
    w: &mut DexWriter<S>,
    plan: &WritePlan<'_>,
    ids: &IdOffsets,
    data: &DataOffsets<'_>,
) {
    let base = w.header_base as usize;
    let version = w.version;
    let (string_ids_size, string_ids_off) = section_pair(plan.count(Pool::String), ids.strings);
    let (type_ids_size, type_ids_off) = section_pair(plan.count(Pool::Type), ids.types);
    let (proto_ids_size, proto_ids_off) = section_pair(plan.count(Pool::Proto), ids.prototypes);
    let (field_ids_size, field_ids_off) = section_pair(plan.count(Pool::Field), ids.fields);
    let (method_ids_size, method_ids_off) = section_pair(plan.count(Pool::Method), ids.methods);
    let (class_defs_size, class_defs_off) = section_pair(plan.classes.len(), ids.classes);
    let (data_size, data_off) = if version.is_container_format() {
        (0, 0)
    } else {
        ((w.pos() - data.start + 3) & !3, data.start)
    };
    let header = RawDexHeader {
        magic: *version.magic_bytes(),
        checksum: U32::ZERO,
        signature: [0; 20],
        file_size: U32::new(w.pos() - w.header_base),
        header_size: U32::new(version.header_size()),
        endian_tag: U32::new(0x1234_5678),
        link_size: U32::ZERO,
        link_off: U32::ZERO,
        map_off: U32::new(data.map),
        string_ids_size,
        string_ids_off,
        type_ids_size,
        type_ids_off,
        proto_ids_size,
        proto_ids_off,
        field_ids_size,
        field_ids_off,
        method_ids_size,
        method_ids_off,
        class_defs_size,
        class_defs_off,
        data_size: U32::new(data_size),
        data_off: U32::new(data_off),
    };
    w.patch(base, header.as_bytes());
    if version.is_container_format() {
        let tail = RawContainerHeaderTail {
            container_size: U32::new(w.pos()),
            header_offset: U32::new(w.header_base),
        };
        w.patch(base + size_of::<RawDexHeader>(), tail.as_bytes());
    }
}

pub(crate) fn sign_member<S: DexSink>(w: &mut DexWriter<S>, span: MemberSpan) -> Result<()> {
    let header_base = span.header as usize;
    let logical_end = span.end as usize;

    let mut signature = sha1::Sha1::new();
    let mut body_checksum = 1;
    w.sink.digest(header_base + 32, logical_end, &mut |chunk| {
        signature.update(chunk);
        body_checksum = adler32(body_checksum, chunk);
    })?;
    let signature = signature.finalize();
    w.patch(header_base + 0x0c, &signature);
    // The checksum covers the signature too, which is only known now.
    let checksum = adler32_combine(
        adler32(1, &signature),
        body_checksum,
        (logical_end - header_base - 32) as u64,
    );
    w.patch_u32(header_base + 0x08, checksum);

    Ok(())
}
