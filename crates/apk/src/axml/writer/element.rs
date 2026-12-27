// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use reseam_bytes::{mut_ref_at, read_ref};
use std::borrow::Cow;

use super::{finalize_node, node_bytes};
use crate::axml::document::AttributeRoles;
use crate::axml::wire::{RawAxmlAttribute, RawAxmlStartElement};
use crate::axml::{ATTRIBUTE_LEN, AxmlAttribute, CHUNK_START_ELEMENT, NONE, NodeMetadata};
use crate::error::{Result, invalid};

/// A start element, its original bytes when nothing about it changed.
pub(super) fn encode_start_element<'a>(
    metadata: &'a NodeMetadata,
    namespace: Option<u32>,
    name: u32,
    attributes: &[AxmlAttribute],
) -> Result<Cow<'a, [u8]>> {
    let (mut bytes, at) = node_bytes(
        metadata,
        CHUNK_START_ELEMENT,
        size_of::<RawAxmlStartElement>(),
    );
    let original = metadata.bytes();
    let original_start = if original.is_empty() {
        None
    } else {
        Some(read_ref::<RawAxmlStartElement>(
            original,
            at,
            "axml start element",
        )?)
    };
    let attr_start = original_start.map_or(size_of::<RawAxmlStartElement>(), |s| {
        s.attr_start.get() as usize
    });
    let raw_stride = original_start.map_or(ATTRIBUTE_LEN, |s| s.attr_size.get() as usize);
    let stride = attributes
        .iter()
        .map(|attr| attr.encoded.len())
        .max()
        .unwrap_or(ATTRIBUTE_LEN)
        .max(raw_stride)
        .max(ATTRIBUTE_LEN);
    let count = original_start.map_or(0, |s| s.attr_count.get() as usize);
    let mut encoded = Vec::with_capacity(attributes.len() * stride);
    for attr in attributes {
        encode_attribute(&mut encoded, attr, stride);
    }
    let original_attrs = original.get(at + attr_start..at + attr_start + count * stride);
    if let Some(orig) = original_start
        && original_attrs == Some(encoded.as_slice())
        && orig.namespace.get() == namespace.unwrap_or(NONE)
        && orig.name.get() == name
    {
        return Ok(Cow::Borrowed(original));
    }
    if attr_start < size_of::<RawAxmlStartElement>() {
        return Err(invalid(
            "axml element",
            "cannot edit an overlapping attribute extension",
        ));
    }
    let suffix = original
        .get(at + attr_start + count * stride..)
        .unwrap_or_default();
    bytes.truncate(at + attr_start);
    bytes.resize(at + attr_start, 0);
    let attr_size = if stride == raw_stride.max(ATTRIBUTE_LEN) {
        raw_stride as u16
    } else {
        u16::try_from(stride)
            .map_err(|_| invalid("axml attribute", "attribute stride exceeds 65535 bytes"))?
    };
    let attr_count = u16::try_from(attributes.len())
        .map_err(|_| invalid("axml element", "more than 65535 attributes"))?;
    let role_index = |role| {
        attributes
            .iter()
            .position(|attr| attr.roles.contains(role))
            .map_or(0, |i| i as u16 + 1)
    };
    let start: &mut RawAxmlStartElement = mut_ref_at(&mut bytes, at);
    start.namespace.set(namespace.unwrap_or(NONE));
    start.name.set(name);
    start.attr_start.set(attr_start as u16);
    start.attr_size.set(attr_size);
    start.attr_count.set(attr_count);
    start.id_index.set(role_index(AttributeRoles::ID));
    start.class_index.set(role_index(AttributeRoles::CLASS));
    start.style_index.set(role_index(AttributeRoles::STYLE));
    bytes.extend(encoded);
    bytes.extend_from_slice(suffix);
    Ok(Cow::Owned(finalize_node(bytes)?))
}

fn encode_attribute(out: &mut Vec<u8>, attr: &AxmlAttribute, stride: usize) {
    let start = out.len();
    out.extend_from_slice(&attr.encoded);
    out.resize(start + stride, 0);
    let raw: &mut RawAxmlAttribute = mut_ref_at(out, start);
    raw.namespace.set(attr.namespace.unwrap_or(NONE));
    raw.name.set(attr.name);
    raw.raw_value.set(attr.raw_value.unwrap_or(NONE));
    if attr.encoded.is_empty() {
        raw.value = attr.value.to_raw();
    } else {
        attr.value.replace_payload(&mut raw.value);
    }
}
