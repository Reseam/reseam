// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use reseam_bytes::{read_ref, require_len};
use std::ops::Range;
use zerocopy::FromBytes;
use zerocopy::little_endian::U32;

use reseam_storage::Bytes;

mod element;

use super::wire::{RawAxmlNodeHeader, RawAxmlPair, RawAxmlText};
use super::{
    AxmlDocument, AxmlEvent, CHUNK_END_ELEMENT, CHUNK_END_NAMESPACE, CHUNK_RESOURCE_IDS,
    CHUNK_START_ELEMENT, CHUNK_START_NAMESPACE, CHUNK_TEXT, CHUNK_XML_DOCUMENT, NONE, NodeMetadata,
};
use crate::chunk::{self, RawChunkHeader};
use crate::error::{Result, invalid};
use crate::res_value::ResValue;
use crate::string_pool::{CHUNK_STRING_POOL, StringPool};

impl AxmlDocument {
    pub fn parse(data: &[u8]) -> Result<Self> {
        Self::parse_bytes(Bytes::from_slice(data))
    }

    /// Parses owned or mapped bytes, retaining opaque chunks and node metadata
    /// against the same backing storage. String encodings are validated before
    /// exposing the document's infallible text queries.
    pub fn parse_bytes(bytes: Bytes) -> Result<Self> {
        let data = bytes.as_bytes();
        let Range {
            start: header_size,
            end,
        } = document_body(data)?;
        let mut string_pool = None;
        let mut resource_ids = Vec::new();
        let mut resource_header = Vec::new();
        let mut elements = Vec::new();
        let mut last = header_size;
        for chunk in chunk::chunks(data, header_size..end, "axml chunk")? {
            last = chunk.range.end;
            let body = &data[chunk.range.clone()];
            let metadata = NodeMetadata {
                data: bytes.clone(),
                range: chunk.range.clone(),
            };
            let at = chunk.header_size;
            elements.push(match chunk.kind {
                CHUNK_STRING_POOL if string_pool.is_none() => {
                    string_pool = Some(StringPool::parse(&bytes, chunk.range)?);
                    AxmlEvent::StringPool
                }
                CHUNK_RESOURCE_IDS if resource_header.is_empty() => {
                    let tail = &body[at..];
                    if !tail.len().is_multiple_of(size_of::<U32>()) {
                        return Err(reseam_bytes::Truncated {
                            section: "axml resource ids",
                            offset: at + tail.len() / size_of::<U32>() * size_of::<U32>(),
                            needed: size_of::<U32>(),
                            available: tail.len() % size_of::<U32>(),
                        }
                        .into());
                    }
                    resource_ids = <[U32]>::ref_from_bytes(tail)
                        .expect("resource id tail length is a multiple of 4")
                        .iter()
                        .map(|id| id.get())
                        .collect();
                    resource_header = body[..at].to_vec();
                    AxmlEvent::ResourceMap
                }
                _ => parse_node(chunk.kind, body, at, metadata)?,
            });
        }
        if last < end {
            elements.push(AxmlEvent::Opaque(NodeMetadata {
                data: bytes.clone(),
                range: last..end,
            }));
        }
        let string_pool =
            string_pool.ok_or_else(|| invalid("axml document", "no string pool found"))?;
        for string in string_pool.iter() {
            string?;
        }
        let header = data[..header_size].to_vec();
        let len = data.len();
        Ok(Self {
            string_pool,
            resource_ids,
            elements,
            header,
            resource_header,
            suffix: NodeMetadata {
                data: bytes,
                range: end..len,
            },
        })
    }
}

fn parse_node(kind: u16, body: &[u8], at: usize, metadata: NodeMetadata) -> Result<AxmlEvent> {
    Ok(match kind {
        CHUNK_START_NAMESPACE | CHUNK_END_NAMESPACE => {
            node_header(body, at)?;
            let pair: &RawAxmlPair = read_ref(body, at, "axml namespace")?;
            let prefix = optional(pair.first.get());
            let uri = pair.second.get();
            if kind == CHUNK_START_NAMESPACE {
                AxmlEvent::StartNamespace {
                    metadata,
                    prefix,
                    uri,
                }
            } else {
                AxmlEvent::EndNamespace {
                    metadata,
                    prefix,
                    uri,
                }
            }
        }
        CHUNK_START_ELEMENT => element::parse_start_element(body, at, metadata)?,
        CHUNK_END_ELEMENT => {
            node_header(body, at)?;
            let pair: &RawAxmlPair = read_ref(body, at, "axml end element")?;
            AxmlEvent::EndElement {
                metadata,
                namespace: optional(pair.first.get()),
                name: pair.second.get(),
            }
        }
        CHUNK_TEXT => {
            node_header(body, at)?;
            let text: &RawAxmlText = read_ref(body, at, "axml text")?;
            AxmlEvent::Text {
                metadata,
                text: text.text.get(),
                value: ResValue::new(text.value.data_type, text.value.data.get()),
            }
        }
        _ => AxmlEvent::Opaque(metadata),
    })
}

pub(super) fn node_header(body: &[u8], header_size: usize) -> Result<()> {
    if header_size < size_of::<RawAxmlNodeHeader>() {
        return Err(invalid("axml node", "header is shorter than 16 bytes"));
    }
    Ok(require_len(body, 0, header_size, "axml node")?)
}

pub(super) fn optional(value: u32) -> Option<u32> {
    (value != NONE).then_some(value)
}

pub(super) fn document_body(data: &[u8]) -> Result<Range<usize>> {
    let header: &RawChunkHeader = read_ref(data, 0, "axml document")?;
    let kind = header.kind.get();
    if kind != CHUNK_XML_DOCUMENT {
        return Err(invalid(
            "axml document",
            format!("expected XML document, got 0x{kind:04x}"),
        ));
    }
    let header_size = header.header_size.get() as usize;
    let end = chunk::chunk_end(data, 0)?;
    if header_size < chunk::HEADER_LEN || header_size > end {
        return Err(invalid("axml document", "invalid header size"));
    }
    Ok(header_size..end)
}
