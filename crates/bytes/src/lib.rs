// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Little-endian fields of binary formats: bounds-checked reads, zero-copy views, and appends.

use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

/// A read that runs past the end of its buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("truncated {section} at offset {offset:#x}: need {needed} bytes, have {available}")]
pub struct Truncated {
    pub section: &'static str,
    pub offset: usize,
    pub needed: usize,
    pub available: usize,
}

pub type Result<T> = std::result::Result<T, Truncated>;

#[inline]
pub fn require_len(buf: &[u8], offset: usize, needed: usize, section: &'static str) -> Result<()> {
    if offset.checked_add(needed).is_none_or(|end| end > buf.len()) {
        return Err(Truncated {
            section,
            offset,
            needed,
            available: buf.len().saturating_sub(offset),
        });
    }
    Ok(())
}

#[inline]
pub fn slice<'a>(
    buf: &'a [u8],
    offset: usize,
    len: usize,
    section: &'static str,
) -> Result<&'a [u8]> {
    require_len(buf, offset, len, section)?;
    Ok(&buf[offset..offset + len])
}

#[inline]
pub fn read_u8(buf: &[u8], offset: usize, section: &'static str) -> Result<u8> {
    Ok(slice(buf, offset, 1, section)?[0])
}

#[inline]
pub fn read_u16(buf: &[u8], offset: usize, section: &'static str) -> Result<u16> {
    require_len(buf, offset, 2, section)?;
    Ok(u16_at(buf, offset))
}

#[inline]
pub fn read_u32(buf: &[u8], offset: usize, section: &'static str) -> Result<u32> {
    require_len(buf, offset, 4, section)?;
    Ok(u32_at(buf, offset))
}

#[inline]
pub fn read_u64(buf: &[u8], offset: usize, section: &'static str) -> Result<u64> {
    require_len(buf, offset, 8, section)?;
    Ok(u64_at(buf, offset))
}

/// Reads at an offset a bounds check already covered; panics past the end.
#[inline]
pub fn u16_at(buf: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([buf[offset], buf[offset + 1]])
}

/// Reads at an offset a bounds check already covered; panics past the end.
#[inline]
pub fn u32_at(buf: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

/// Reads at an offset a bounds check already covered; panics past the end.
#[inline]
pub fn u64_at(buf: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(
        buf[offset..offset + 8]
            .try_into()
            .expect("an eight-byte range converts to an array"),
    )
}

/// Reads at an offset a bounds check already covered; panics past the end.
#[inline]
pub fn i32_at(buf: &[u8], offset: usize) -> i32 {
    u32_at(buf, offset) as i32
}

#[inline]
pub fn read_ref<'a, T: FromBytes + KnownLayout + Immutable + Unaligned>(
    buf: &'a [u8],
    offset: usize,
    section: &'static str,
) -> Result<&'a T> {
    let bytes = slice(buf, offset, size_of::<T>(), section)?;
    Ok(T::ref_from_bytes(bytes).expect("slice length matches T and T is Unaligned"))
}

/// Borrows `T` at an offset a bounds check already covered; panics past the end.
#[inline]
pub fn ref_at<T: FromBytes + KnownLayout + Immutable + Unaligned>(buf: &[u8], offset: usize) -> &T {
    let bytes = &buf[offset..offset + size_of::<T>()];
    T::ref_from_bytes(bytes).expect("slice length matches T and T is Unaligned")
}

/// Borrows `count` contiguous `T` values at an offset a bounds check already covered; panics past the end.
#[inline]
pub fn slice_at<T: FromBytes + Immutable + Unaligned>(
    buf: &[u8],
    offset: usize,
    count: usize,
) -> &[T] {
    let len = count
        .checked_mul(size_of::<T>())
        .expect("array byte length fits in usize");
    let bytes = &buf[offset..offset + len];
    <[T]>::ref_from_bytes(bytes).expect("slice length is a multiple of T and T is Unaligned")
}

/// Borrows mutable `T` at an offset a bounds check already covered; panics past the end.
#[inline]
pub fn mut_ref_at<T: FromBytes + IntoBytes + KnownLayout + Immutable + Unaligned>(
    buf: &mut [u8],
    offset: usize,
) -> &mut T {
    let bytes = &mut buf[offset..offset + size_of::<T>()];
    T::mut_from_bytes(bytes).expect("slice length matches T and T is Unaligned")
}

/// Borrows `count` contiguous mutable `T` values at an offset a bounds check already covered; panics past the end.
#[inline]
pub fn mut_slice_at<T: FromBytes + IntoBytes + Immutable + Unaligned>(
    buf: &mut [u8],
    offset: usize,
    count: usize,
) -> &mut [T] {
    let len = count
        .checked_mul(size_of::<T>())
        .expect("array byte length fits in usize");
    let bytes = &mut buf[offset..offset + len];
    <[T]>::mut_from_bytes(bytes).expect("slice length is a multiple of T and T is Unaligned")
}

#[inline]
pub fn write_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

#[inline]
pub fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use zerocopy::little_endian::{U16, U32};

    #[derive(
        Debug, Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
    )]
    #[repr(C)]
    struct Pair {
        a: U16,
        b: U32,
    }

    #[test]
    fn reads_and_slices_unaligned_records() {
        let mut buf = vec![0xffu8];
        let p1 = Pair {
            a: U16::new(0x1234),
            b: U32::new(0x5678_9abc),
        };
        let p2 = Pair {
            a: U16::new(0x00ff),
            b: U32::new(0xdead_beef),
        };
        buf.extend_from_slice(p1.as_bytes());
        buf.extend_from_slice(p2.as_bytes());

        assert_eq!(read_ref::<Pair>(&buf, 1, "pair"), Ok(&p1));
        assert_eq!(ref_at::<Pair>(&buf, 7), &p2);
        assert_eq!(slice_at::<Pair>(&buf, 1, 2), &[p1, p2]);
        assert!(read_ref::<Pair>(&buf, 8, "pair").is_err());

        mut_slice_at::<Pair>(&mut buf, 1, 2)[1].a = U16::new(0x4242);
        assert_eq!(ref_at::<Pair>(&buf, 7).a.get(), 0x4242);
        mut_ref_at::<Pair>(&mut buf, 1).b = U32::new(0x1122_3344);
        assert_eq!(ref_at::<Pair>(&buf, 1).b.get(), 0x1122_3344);
    }
}
