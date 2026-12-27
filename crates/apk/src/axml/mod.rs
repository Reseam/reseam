// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Android binary XML: parsing, editing, serializing, and compiling from text.

mod adopt;
pub mod android_attrs;
mod bind;
mod compiler;
mod document;
mod edit;
mod inline;
mod manifest;
mod print;
mod probe;
mod query;
mod reader;
mod reference;
mod text;
mod tree;
mod value;
mod wire;
mod writer;

pub use android_attrs::{
    android_attr_res_id, android_attr_symbol, android_attr_value_name, android_res_id,
    android_res_name,
};
pub use compiler::{build_document, compile_xml, is_compiled_axml};
pub use document::{AxmlAttribute, AxmlDocument, AxmlEvent, NodeMetadata};
pub use inline::{AAPT_NS, CompiledXmlResource, compile_resource_file};
pub use tree::{children, element_end, parent};
pub use value::{AttributeValue, attribute_symbols, parse_value};

pub const ANDROID_NS: &str = "http://schemas.android.com/apk/res/android";
pub const APP_NS: &str = "http://schemas.android.com/apk/res-auto";
/// Build-time hints. aapt strips them, and so does the compiler.
pub const TOOLS_NS: &str = "http://schemas.android.com/tools";

const CHUNK_XML_DOCUMENT: u16 = 0x0003;
const CHUNK_RESOURCE_IDS: u16 = 0x0180;
const CHUNK_START_NAMESPACE: u16 = 0x0100;
const CHUNK_END_NAMESPACE: u16 = 0x0101;
const CHUNK_START_ELEMENT: u16 = 0x0102;
const CHUNK_END_ELEMENT: u16 = 0x0103;
const CHUNK_TEXT: u16 = 0x0104;
const NONE: u32 = 0xFFFF_FFFF;
/// The attribute record Android reads; parsed records may carry more.
const ATTRIBUTE_LEN: usize = 20;
