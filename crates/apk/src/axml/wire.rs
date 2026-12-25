// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! On-disk little-endian Android binary XML records borrowed and written without copying or
//! alignment requirements.

use zerocopy::little_endian::{U16, U32};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::chunk::RawChunkHeader;
use crate::res_value::RawResValue;

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(super) struct RawAxmlNodeHeader {
    pub chunk: RawChunkHeader,
    pub line_number: U32,
    pub comment: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(super) struct RawAxmlPair {
    pub first: U32,
    pub second: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(super) struct RawAxmlText {
    pub text: U32,
    pub value: RawResValue,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(super) struct RawAxmlStartElement {
    pub namespace: U32,
    pub name: U32,
    pub attr_start: U16,
    pub attr_size: U16,
    pub attr_count: U16,
    pub id_index: U16,
    pub class_index: U16,
    pub style_index: U16,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(super) struct RawAxmlAttribute {
    pub namespace: U32,
    pub name: U32,
    pub raw_value: U32,
    pub value: RawResValue,
}

const _: () = {
    assert!(size_of::<RawAxmlNodeHeader>() == 16);
    assert!(size_of::<RawAxmlPair>() == 8);
    assert!(size_of::<RawAxmlText>() == 12);
    assert!(size_of::<RawAxmlStartElement>() == 20);
    assert!(size_of::<RawAxmlAttribute>() == 20);
};
