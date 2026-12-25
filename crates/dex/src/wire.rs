// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! On-disk little-endian DEX records borrowed and written without copying or alignment requirements.

use zerocopy::little_endian::{I32, U16, U32};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawDexHeader {
    pub magic: [u8; 8],
    pub checksum: U32,
    pub signature: [u8; 20],
    pub file_size: U32,
    pub header_size: U32,
    pub endian_tag: U32,
    pub link_size: U32,
    pub link_off: U32,
    pub map_off: U32,
    pub string_ids_size: U32,
    pub string_ids_off: U32,
    pub type_ids_size: U32,
    pub type_ids_off: U32,
    pub proto_ids_size: U32,
    pub proto_ids_off: U32,
    pub field_ids_size: U32,
    pub field_ids_off: U32,
    pub method_ids_size: U32,
    pub method_ids_off: U32,
    pub class_defs_size: U32,
    pub class_defs_off: U32,
    pub data_size: U32,
    pub data_off: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawContainerHeaderTail {
    pub container_size: U32,
    pub header_offset: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawMapItem {
    pub type_code: U16,
    pub unused: U16,
    pub size: U32,
    pub offset: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawProtoId {
    pub shorty_idx: U32,
    pub return_type_idx: U32,
    pub parameters_off: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawFieldId {
    pub class: U16,
    pub type_: U16,
    pub name: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawMethodId {
    pub class: U16,
    pub proto: U16,
    pub name: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawClassDefItem {
    pub class_type: U32,
    pub access_flags: U32,
    pub superclass: U32,
    pub interfaces_off: U32,
    pub source_file: U32,
    pub annotations_off: U32,
    pub class_data_off: U32,
    pub static_values_off: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawMethodHandle {
    pub handle_type: U16,
    pub unused1: U16,
    pub member_id: U16,
    pub unused2: U16,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawCodeItemHeader {
    pub registers_size: U16,
    pub ins_size: U16,
    pub outs_size: U16,
    pub tries_size: U16,
    pub debug_info_off: U32,
    pub insns_size: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawTryItem {
    pub start_addr: U32,
    pub insn_count: U16,
    pub handler_off: U16,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawAnnotationsDirectoryHeader {
    pub class_annotations_off: U32,
    pub fields_size: U32,
    pub methods_size: U32,
    pub parameters_size: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawMemberAnnotation {
    pub member_idx: U32,
    pub annotations_off: U32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawPackedSwitchHeader {
    pub ident: U16,
    pub size: U16,
    pub first_key: I32,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C)]
pub(crate) struct RawFillArrayHeader {
    pub ident: U16,
    pub element_width: U16,
    pub size: U32,
}

const _: () = {
    assert!(size_of::<RawDexHeader>() == 0x70);
    assert!(size_of::<RawContainerHeaderTail>() == 8);
    assert!(size_of::<RawMapItem>() == 12);
    assert!(size_of::<RawProtoId>() == 12);
    assert!(size_of::<RawFieldId>() == 8);
    assert!(size_of::<RawMethodId>() == 8);
    assert!(size_of::<RawClassDefItem>() == 32);
    assert!(size_of::<RawMethodHandle>() == 8);
    assert!(size_of::<RawCodeItemHeader>() == 16);
    assert!(size_of::<RawTryItem>() == 8);
    assert!(size_of::<RawAnnotationsDirectoryHeader>() == 16);
    assert!(size_of::<RawMemberAnnotation>() == 8);
    assert!(size_of::<RawPackedSwitchHeader>() == 8);
    assert!(size_of::<RawFillArrayHeader>() == 8);
};
