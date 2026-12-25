// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

mod element;

use super::wire::{RawAxmlNodeHeader, RawAxmlPair, RawAxmlStartElement, RawAxmlText};
use super::{
    AxmlDocument, AxmlEvent, CHUNK_END_ELEMENT, CHUNK_END_NAMESPACE, CHUNK_RESOURCE_IDS,
    CHUNK_START_ELEMENT, CHUNK_START_NAMESPACE, CHUNK_TEXT, CHUNK_XML_DOCUMENT, NONE, NodeMetadata,
};
use crate::chunk::{self, RawChunkHeader, write_header};
use crate::error::{Result, invalid};
use reseam_bytes::{mut_ref_at, ref_at};
use zerocopy::IntoBytes;
use zerocopy::little_endian::{U16, U32};

impl AxmlDocument {
    pub fn serialize(&self) -> Result<Vec<u8>> {
        let mut body = Vec::new();
        let pool = self.string_pool.plan()?;
        let has_pool = self
            .elements
            .iter()
            .any(|event| matches!(event, AxmlEvent::StringPool));
        let has_ids = self
            .elements
            .iter()
            .any(|event| matches!(event, AxmlEvent::ResourceMap));
        if !has_pool {
            pool.write(&mut body)?;
        }
        if !has_ids && !self.resource_ids.is_empty() {
            self.encode_resource_ids(&mut body)?;
        }
        for event in &self.elements {
            match event {
                AxmlEvent::StringPool => pool.write(&mut body)?,
                AxmlEvent::ResourceMap => self.encode_resource_ids(&mut body)?,
                _ => encode_event(&mut body, event)?,
            }
        }
        let header_size = self.header.len().max(chunk::HEADER_LEN);
        let size = u32::try_from(header_size + body.len())
            .map_err(|_| invalid("axml document", "document exceeds 4 GiB"))?;
        let mut out = if self.header.is_empty() {
            let mut out = Vec::new();
            write_header(
                &mut out,
                CHUNK_XML_DOCUMENT,
                chunk::HEADER_LEN as u16,
                size as usize,
            );
            out
        } else {
            let mut out = self.header.clone();
            mut_ref_at::<RawChunkHeader>(&mut out, 0).size.set(size);
            out
        };
        out.extend(body);
        out.extend_from_slice(self.suffix.bytes());
        Ok(out)
    }

    fn encode_resource_ids(&self, out: &mut Vec<u8>) -> Result<()> {
        let mut header = if self.resource_header.is_empty() {
            let mut header = Vec::new();
            write_header(&mut header, CHUNK_RESOURCE_IDS, chunk::HEADER_LEN as u16, 0);
            header
        } else {
            self.resource_header.clone()
        };
        let size = u32::try_from(header.len() + self.resource_ids.len() * size_of::<U32>())
            .map_err(|_| invalid("axml resource map", "map exceeds 4 GiB"))?;
        mut_ref_at::<RawChunkHeader>(&mut header, 0).size.set(size);
        out.extend(header);
        #[cfg(target_endian = "little")]
        out.extend_from_slice(self.resource_ids.as_slice().as_bytes());
        #[cfg(not(target_endian = "little"))]
        for &id in &self.resource_ids {
            out.extend_from_slice(&id.to_le_bytes());
        }
        Ok(())
    }
}

pub(super) fn node_bytes(metadata: &NodeMetadata, kind: u16, body_size: usize) -> (Vec<u8>, usize) {
    let original = metadata.bytes();
    if !original.is_empty() {
        let chunk: &RawChunkHeader = ref_at(original, 0);
        let header_size = chunk.header_size.get() as usize;
        let end = if kind == CHUNK_START_ELEMENT {
            let start: &RawAxmlStartElement = ref_at(original, header_size);
            header_size + start.attr_start.get() as usize
        } else {
            original.len()
        };
        return (original[..end].to_vec(), header_size);
    }
    let header_len = size_of::<RawAxmlNodeHeader>();
    let mut bytes = Vec::with_capacity(header_len + body_size);
    let node = RawAxmlNodeHeader {
        chunk: RawChunkHeader {
            kind: U16::new(kind),
            header_size: U16::new(header_len as u16),
            size: U32::new((header_len + body_size) as u32),
        },
        line_number: U32::ZERO,
        comment: U32::new(NONE),
    };
    bytes.extend_from_slice(node.as_bytes());
    bytes.resize(header_len + body_size, 0);
    (bytes, header_len)
}

fn encode_event(out: &mut Vec<u8>, event: &AxmlEvent) -> Result<()> {
    let bytes = match event {
        AxmlEvent::StartNamespace {
            metadata,
            prefix,
            uri,
        }
        | AxmlEvent::EndNamespace {
            metadata,
            prefix,
            uri,
        } => {
            let kind = if matches!(event, AxmlEvent::StartNamespace { .. }) {
                CHUNK_START_NAMESPACE
            } else {
                CHUNK_END_NAMESPACE
            };
            let (mut bytes, at) = node_bytes(metadata, kind, size_of::<RawAxmlPair>());
            let pair: &mut RawAxmlPair = mut_ref_at(&mut bytes, at);
            pair.first.set(prefix.unwrap_or(NONE));
            pair.second.set(*uri);
            bytes
        }
        AxmlEvent::StartElement {
            metadata,
            namespace,
            name,
            attributes,
        } => {
            let bytes = element::encode_start_element(metadata, *namespace, *name, attributes)?;
            out.extend_from_slice(&bytes);
            return Ok(());
        }
        AxmlEvent::EndElement {
            metadata,
            namespace,
            name,
        } => {
            let (mut bytes, at) = node_bytes(metadata, CHUNK_END_ELEMENT, size_of::<RawAxmlPair>());
            let pair: &mut RawAxmlPair = mut_ref_at(&mut bytes, at);
            pair.first.set(namespace.unwrap_or(NONE));
            pair.second.set(*name);
            bytes
        }
        AxmlEvent::Text {
            metadata,
            text,
            value,
        } => {
            let (mut bytes, at) = node_bytes(metadata, CHUNK_TEXT, size_of::<RawAxmlText>());
            let is_new = metadata.bytes().is_empty();
            let raw: &mut RawAxmlText = mut_ref_at(&mut bytes, at);
            raw.text.set(*text);
            if is_new {
                raw.value = value.to_raw();
            } else {
                value.replace_payload(&mut raw.value);
            }
            bytes
        }
        AxmlEvent::Opaque(metadata) => {
            out.extend_from_slice(metadata.bytes());
            return Ok(());
        }
        AxmlEvent::StringPool | AxmlEvent::ResourceMap => return Ok(()),
    };
    out.extend(finalize_node(bytes)?);
    Ok(())
}

pub(super) fn finalize_node(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    let size =
        u32::try_from(bytes.len()).map_err(|_| invalid("axml node", "node exceeds 4 GiB"))?;
    mut_ref_at::<RawChunkHeader>(&mut bytes, 0).size.set(size);
    Ok(bytes)
}
