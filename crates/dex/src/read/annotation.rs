// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::encoded_value::read_encoded_annotation_with_opts;
use crate::error::{Result, invalid_annotation_visibility};
use crate::model::annotation::{
    AnnotationElement, AnnotationItem, AnnotationVisibility, AnnotationsDirectory,
};
use crate::model::metadata::MetadataItem;
use crate::model::{FieldIdx, MethodIdx};
use crate::options::ParseOptions;
use crate::wire::{RawAnnotationsDirectoryHeader, RawMemberAnnotation};
use reseam_bytes::{read_ref, read_u8, read_u32, slice_at};
use zerocopy::little_endian::U32;

pub fn read_annotations_directory(
    buf: &[u8],
    off: u32,
    opts: ParseOptions,
) -> Result<AnnotationsDirectory> {
    let base = off as usize;
    let header: &RawAnnotationsDirectoryHeader = read_ref(buf, base, "annotations directory")?;
    let class_annotations_off = header.class_annotations_off.get();
    let fields_size = header.fields_size.get() as usize;
    let methods_size = header.methods_size.get() as usize;
    let params_size = header.parameters_size.get() as usize;

    let mut pos = base + size_of::<RawAnnotationsDirectoryHeader>();
    let entry_size = size_of::<RawMemberAnnotation>();

    crate::error::require_array(buf, pos, fields_size, entry_size, "annotations directory")?;
    let field_annotations = slice_at::<RawMemberAnnotation>(buf, pos, fields_size)
        .iter()
        .map(|entry| {
            Ok((
                FieldIdx(entry.member_idx.get()),
                read_annotation_set(buf, entry.annotations_off.get(), opts)?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    pos += fields_size * entry_size;

    crate::error::require_array(buf, pos, methods_size, entry_size, "annotations directory")?;
    let method_annotations = slice_at::<RawMemberAnnotation>(buf, pos, methods_size)
        .iter()
        .map(|entry| {
            Ok((
                MethodIdx(entry.member_idx.get()),
                read_annotation_set(buf, entry.annotations_off.get(), opts)?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    pos += methods_size * entry_size;

    crate::error::require_array(buf, pos, params_size, entry_size, "annotations directory")?;
    let parameter_annotations = slice_at::<RawMemberAnnotation>(buf, pos, params_size)
        .iter()
        .map(|entry| {
            Ok((
                MethodIdx(entry.member_idx.get()),
                read_annotation_set_ref_list(buf, entry.annotations_off.get(), opts)?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;

    let class_annotations = if class_annotations_off != 0 {
        read_annotation_set(buf, class_annotations_off, opts)?
    } else {
        Vec::new()
    };

    Ok(AnnotationsDirectory {
        class: class_annotations,
        fields: field_annotations,
        methods: method_annotations,
        parameters: parameter_annotations,
    })
}

pub fn read_annotation_set(
    buf: &[u8],
    off: u32,
    opts: ParseOptions,
) -> Result<Vec<AnnotationItem>> {
    let base = off as usize;
    let size = read_u32(buf, base, "annotation set")? as usize;
    crate::error::require_array(buf, base + 4, size, size_of::<U32>(), "annotation set")?;
    slice_at::<U32>(buf, base + 4, size)
        .iter()
        .map(|item_off| read_annotation_item(buf, item_off.get(), opts))
        .collect()
}

fn read_annotation_set_ref_list(
    buf: &[u8],
    off: u32,
    opts: ParseOptions,
) -> Result<Vec<Vec<AnnotationItem>>> {
    let base = off as usize;
    let size = read_u32(buf, base, "annotation set ref list")? as usize;
    crate::error::require_array(
        buf,
        base + 4,
        size,
        size_of::<U32>(),
        "annotation set ref list",
    )?;
    slice_at::<U32>(buf, base + 4, size)
        .iter()
        .map(|set_off| {
            let set_off = set_off.get();
            if set_off != 0 {
                read_annotation_set(buf, set_off, opts)
            } else {
                Ok(Vec::new())
            }
        })
        .collect()
}

fn read_annotation_item(buf: &[u8], off: u32, opts: ParseOptions) -> Result<AnnotationItem> {
    let pos = off as usize;
    let visibility_byte = read_u8(buf, pos, "annotation item")?;
    let visibility = AnnotationVisibility::from_u8(visibility_byte)
        .ok_or_else(|| invalid_annotation_visibility(visibility_byte))?;

    let (annotation, _size) = read_encoded_annotation_with_opts(buf, pos + 1, opts)?;

    Ok(AnnotationItem {
        visibility,
        type_: annotation.type_,
        elements: annotation
            .elements
            .into_iter()
            .map(|e| AnnotationElement {
                name: e.name,
                value: e.value,
            })
            .collect(),
    })
}

impl MetadataItem for AnnotationsDirectory {
    fn decode(source: &[u8], offset: u32, options: ParseOptions) -> Result<Self> {
        read_annotations_directory(source, offset, options)
    }
}
