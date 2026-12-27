// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::DexBytes;
use crate::error::{Result, invalid, invalid_call_site, invalid_method_handle_type, require_array};
use crate::model::encoded_value::EncodedValue;
use crate::model::method_handle::{
    CallSiteItem, MethodHandle, MethodHandleMember, MethodHandleType,
};
use crate::model::{FieldIdx, MethodIdx};
use crate::options::ParseOptions;
use crate::wire::RawMethodHandle;
use reseam_bytes::{read_ref, ref_at};
use std::borrow::Cow;
use zerocopy::little_endian::U32;

/// A record whose encoded representation may reference variable-size data.
pub(crate) trait FileRecord: Clone {
    const SIZE: usize;
    fn read(buf: &[u8], offset: usize, index: u32, options: ParseOptions) -> Result<Self>;
}

/// File-backed records with appended owned entries. Reads borrow authored entries
/// and decode only one file entry; indices remain stable when appending.
#[derive(Debug, Clone)]
pub(crate) struct FileTable<T> {
    raw: Option<DexBytes>,
    offset: usize,
    count: usize,
    options: ParseOptions,
    tail: Vec<T>,
}

impl<T> Default for FileTable<T> {
    fn default() -> Self {
        Self {
            raw: None,
            offset: 0,
            count: 0,
            options: ParseOptions::default(),
            tail: Vec::new(),
        }
    }
}

impl<T: FileRecord> FileTable<T> {
    pub(crate) fn from_raw(
        raw: DexBytes,
        offset: u32,
        count: u32,
        options: ParseOptions,
    ) -> Result<Self> {
        require_array(
            raw.as_bytes(),
            offset as usize,
            count as usize,
            T::SIZE,
            "data table",
        )?;
        let table = Self {
            raw: Some(raw),
            offset: offset as usize,
            count: count as usize,
            options,
            tail: Vec::new(),
        };
        Ok(table)
    }
    pub fn len(&self) -> usize {
        self.count + self.tail.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Returns an error for a missing index or malformed referenced data.
    pub fn get(&self, index: usize) -> Result<Cow<'_, T>> {
        if index < self.count {
            let raw = self.raw.as_ref().expect("file entries retain their source");
            T::read(
                raw.as_bytes(),
                self.offset + index * T::SIZE,
                index as u32,
                self.options,
            )
            .map(Cow::Owned)
        } else {
            self.tail
                .get(index - self.count)
                .map(Cow::Borrowed)
                .ok_or_else(|| {
                    invalid(
                        "data table",
                        format!("index {index} exceeds {} records", self.len()),
                    )
                })
        }
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Result<Cow<'_, T>>> {
        (0..self.len()).map(|index| self.get(index))
    }
    pub(crate) fn push(&mut self, record: T) -> usize {
        let index = self.len();
        self.tail.push(record);
        index
    }

    /// The index of a record equal to `record`. Only the indices in
    /// `candidates` are compared when it is given.
    pub(crate) fn find(
        &self,
        record: &T,
        candidates: Option<impl IntoIterator<Item = u32>>,
    ) -> Result<Option<usize>>
    where
        T: PartialEq,
    {
        let equal = |index: usize| Ok::<_, crate::DexError>(*self.get(index)? == *record);
        match candidates {
            Some(candidates) => {
                for index in candidates {
                    if equal(index as usize)? {
                        return Ok(Some(index as usize));
                    }
                }
            }
            None => {
                for index in 0..self.len() {
                    if equal(index)? {
                        return Ok(Some(index));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Drops the records pushed after the table held `len`.
    pub(crate) fn truncate(&mut self, len: usize) {
        assert!(len >= self.count, "only pushed records are truncated");
        self.tail.truncate(len - self.count);
    }
}

impl FileRecord for MethodHandle {
    const SIZE: usize = size_of::<RawMethodHandle>();
    fn read(buf: &[u8], offset: usize, _: u32, _: ParseOptions) -> Result<Self> {
        require_array(buf, offset, 1, Self::SIZE, "method handle")?;
        let raw: &RawMethodHandle = ref_at(buf, offset);
        let value = raw.handle_type.get();
        let handle_type =
            MethodHandleType::from_u16(value).ok_or_else(|| invalid_method_handle_type(value))?;
        let index = u32::from(raw.member_id.get());
        let member = if handle_type.is_field() {
            MethodHandleMember::Field(FieldIdx(index))
        } else {
            MethodHandleMember::Method(MethodIdx(index))
        };
        Ok(Self {
            handle_type,
            member,
        })
    }
}

impl FileRecord for CallSiteItem {
    const SIZE: usize = size_of::<U32>();
    fn read(buf: &[u8], offset: usize, index: u32, options: ParseOptions) -> Result<Self> {
        let offset = read_ref::<U32>(buf, offset, "call site id")?.get() as usize;
        let (mut values, _) =
            crate::read::encoded_value::read_encoded_array_with_opts(buf, offset, options)?;
        let [
            EncodedValue::MethodHandle(bootstrap_method),
            EncodedValue::String(method_name),
            EncodedValue::MethodType(method_type),
            ..,
        ] = values.as_slice()
        else {
            return Err(invalid_call_site(
                index,
                "expected a method handle, name, and method type",
            ));
        };
        let (bootstrap_method, method_name) = (*bootstrap_method, *method_name);
        let method_type = *method_type;
        let extra_arguments = values.split_off(3);
        Ok(Self {
            bootstrap_method,
            method_name,
            method_type,
            extra_arguments,
        })
    }
}
