// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::IdRecord;
use crate::error::Result;
use crate::model::{FieldId, MethodId, ProtoIdx, Prototype, StringIdx, TypeIdx, TypeList};
use crate::read::type_list::{read_type_list, validate_type_list};
use crate::wire::{RawFieldId, RawMethodId, RawProtoId};
use reseam_bytes::ref_at;
use zerocopy::little_endian::U32;

impl IdRecord for StringIdx {
    const SIZE: usize = size_of::<U32>();
    type Key<'a> = u32;

    fn read(buf: &[u8], off: usize) -> Self {
        StringIdx(ref_at::<U32>(buf, off).get())
    }

    fn key(&self) -> u32 {
        self.0
    }
}

impl IdRecord for Prototype {
    const SIZE: usize = size_of::<RawProtoId>();
    type Key<'a> = (TypeIdx, &'a [TypeIdx]);

    fn read(buf: &[u8], off: usize) -> Self {
        let raw: &RawProtoId = ref_at(buf, off);
        let params_off = raw.parameters_off.get() as usize;
        let parameters = if params_off == 0 {
            TypeList::new()
        } else {
            read_type_list(buf, params_off)
        };
        Prototype {
            shorty: StringIdx(raw.shorty_idx.get()),
            return_type: TypeIdx(raw.return_type_idx.get()),
            parameters,
        }
    }

    fn validate(buf: &[u8], off: usize) -> Result<()> {
        let params_off = ref_at::<RawProtoId>(buf, off).parameters_off.get();
        if params_off != 0 {
            validate_type_list(buf, params_off as usize)?;
        }
        Ok(())
    }

    fn key(&self) -> (TypeIdx, &[TypeIdx]) {
        (self.return_type, &self.parameters)
    }
}

impl IdRecord for FieldId {
    const SIZE: usize = size_of::<RawFieldId>();
    type Key<'a> = &'a Self;

    fn read(buf: &[u8], off: usize) -> Self {
        let raw: &RawFieldId = ref_at(buf, off);
        FieldId {
            class: TypeIdx(u32::from(raw.class.get())),
            type_: TypeIdx(u32::from(raw.type_.get())),
            name: StringIdx(raw.name.get()),
        }
    }

    fn key(&self) -> &Self {
        self
    }
}

impl IdRecord for MethodId {
    const SIZE: usize = size_of::<RawMethodId>();
    type Key<'a> = &'a Self;

    fn read(buf: &[u8], off: usize) -> Self {
        let raw: &RawMethodId = ref_at(buf, off);
        MethodId {
            class: TypeIdx(u32::from(raw.class.get())),
            proto: ProtoIdx(u32::from(raw.proto.get())),
            name: StringIdx(raw.name.get()),
        }
    }

    fn key(&self) -> &Self {
        self
    }
}
