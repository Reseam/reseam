// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::error::Result;
use crate::model::{TypeIdx, TypeList};
use reseam_bytes::{read_u32, slice_at, u32_at};
use zerocopy::little_endian::U16;

pub(crate) fn read_type_list(buf: &[u8], off: usize) -> TypeList {
    let size = u32_at(buf, off) as usize;
    slice_at::<U16>(buf, off + 4, size)
        .iter()
        .map(|entry| TypeIdx(u32::from(entry.get())))
        .collect()
}

pub(crate) fn validate_type_list(buf: &[u8], off: usize) -> Result<()> {
    let size = read_u32(buf, off, "type list")? as usize;
    crate::error::require_array(buf, off + 4, size, size_of::<U16>(), "type list")?;
    Ok(())
}
