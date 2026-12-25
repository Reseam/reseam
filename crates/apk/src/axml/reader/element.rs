// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{node_header, optional};
use crate::axml::document::AttributeRoles;
use crate::axml::wire::{RawAxmlAttribute, RawAxmlStartElement};
use crate::axml::{ATTRIBUTE_LEN, AxmlAttribute, AxmlEvent, NodeMetadata};
use crate::error::{Result, invalid, malformed};
use crate::res_value::ResValue;
use reseam_bytes::{read_ref, ref_at, require_len};

/// A start element and its attributes, each keeping its encoded bytes and
/// the special roles the element gives it.
pub(super) fn parse_start_element(
    body: &[u8],
    header_size: usize,
    metadata: NodeMetadata,
) -> Result<AxmlEvent> {
    node_header(body, header_size)?;
    let start: &RawAxmlStartElement = read_ref(body, header_size, "axml start element")?;
    let namespace = optional(start.namespace.get());
    let name = start.name.get();
    let attr_start = start.attr_start.get() as usize;
    let attr_size = match start.attr_size.get() as usize {
        0 => ATTRIBUTE_LEN,
        size if size < ATTRIBUTE_LEN => {
            return Err(malformed(
                "axml start element",
                metadata.range.start + header_size + 10,
                "attribute stride is smaller than 20 bytes",
            ));
        }
        size => size,
    };
    let attr_count = start.attr_count.get() as usize;
    let attrs_offset = header_size + attr_start;
    let attrs_len = attr_count
        .checked_mul(attr_size)
        .ok_or_else(|| invalid("axml attributes", "attribute data size overflows"))?;
    require_len(body, attrs_offset, attrs_len, "axml attributes")?;
    let roles = [
        (AttributeRoles::ID, start.id_index.get()),
        (AttributeRoles::CLASS, start.class_index.get()),
        (AttributeRoles::STYLE, start.style_index.get()),
    ];
    let attributes = (0..attr_count)
        .map(|i| {
            let at = attrs_offset + i * attr_size;
            let raw: &RawAxmlAttribute = ref_at(body, at);
            let mut attr = AxmlAttribute::new(
                optional(raw.namespace.get()),
                raw.name.get(),
                ResValue::new(raw.value.data_type, raw.value.data.get()),
            );
            attr.raw_value = optional(raw.raw_value.get());
            attr.encoded = body[at..at + attr_size].to_vec();
            attr.roles = roles
                .iter()
                .filter(|&&(_, index)| usize::from(index) == i + 1)
                .fold(AttributeRoles::empty(), |roles, &(role, _)| roles | role);
            attr
        })
        .collect();
    Ok(AxmlEvent::StartElement {
        metadata,
        namespace,
        name,
        attributes,
    })
}
