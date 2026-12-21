// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cmp::Ordering;

use crate::error::{Result, invalid_mutf8};
use crate::options::ParseOptions;

pub fn decode_mutf8(bytes: &[u8]) -> Result<String> {
    decode_mutf8_with_opts(bytes, 0, ParseOptions::default())
}

/// Decodes DEX UTF-16 units for display. Unpaired surrogates display as U+FFFD;
/// their exact identity remains available through the encoded payload.
pub fn decode_mutf8_with_opts(bytes: &[u8], offset: usize, opts: ParseOptions) -> Result<String> {
    let mut error = None;
    let units = checked_units(bytes, offset, opts)
        .map_while(|unit| match unit {
            Ok(unit) => Some(unit),
            Err(cause) => {
                error = Some(cause);
                None
            }
        })
        .fuse();
    let text = char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    match error {
        Some(error) => Err(error),
        None => Ok(text),
    }
}

/// Decodes a payload for display, replacing malformed sequences and unpaired surrogates.
pub fn decode_mutf8_lossy(bytes: &[u8]) -> String {
    char::decode_utf16(mutf8_units(bytes))
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Validates encoding and counts UTF-16 units, including unpaired surrogates accepted by ART.
pub fn utf16_units(bytes: &[u8], offset: usize, opts: ParseOptions) -> Result<u32> {
    checked_units(bytes, offset, opts).try_fold(0u32, |count, unit| {
        unit?;
        count
            .checked_add(1)
            .ok_or_else(|| invalid_mutf8(offset, "UTF-16 length exceeds u32"))
    })
}

/// Iterates exact UTF-16 units; malformed byte groups yield the replacement unit.
pub fn mutf8_units(bytes: &[u8]) -> impl Iterator<Item = u16> + '_ {
    checked_units(bytes, 0, ParseOptions::default()).map(|unit| unit.unwrap_or(0xfffd))
}

fn checked_units(
    bytes: &[u8],
    offset: usize,
    opts: ParseOptions,
) -> impl Iterator<Item = Result<u16>> + use<'_> {
    let lenient = opts.mutf8 == crate::options::Validation::Permissive;
    let mut position = 0;
    std::iter::from_fn(move || {
        let lead = *bytes.get(position)?;
        if lead == 0 {
            return None;
        }
        let start = position;
        position += 1;
        let (width, mask, min_unit) = match lead {
            0x01..=0x7f => return Some(Ok(u16::from(lead))),
            0xc0..=0xdf => (2, 0x1f, 0x80u16),
            0xe0..=0xef => (3, 0x0f, 0x800u16),
            _ => {
                return Some(if lenient {
                    Ok(0xfffd)
                } else {
                    Err(invalid_mutf8(offset + start, "invalid start byte"))
                });
            }
        };
        let Some(group) = bytes.get(start..start + width) else {
            position = bytes.len();
            return Some(Err(invalid_mutf8(offset + start, "truncated sequence")));
        };
        if !group[1..].iter().all(|b| b & 0xc0 == 0x80) {
            return Some(if lenient {
                Ok(0xfffd)
            } else {
                Err(invalid_mutf8(offset + start, "invalid continuation"))
            });
        }
        let unit = group[1..].iter().fold(u16::from(lead & mask), |acc, b| {
            (acc << 6) | u16::from(b & 0x3f)
        });
        // MUTF-8 encodes U+0000 as 0xc0 0x80; other short units in multi-byte form are overlong.
        let overlong = unit < min_unit && !(width == 2 && unit == 0);
        if !lenient && overlong {
            return Some(Err(invalid_mutf8(offset + start, "overlong sequence")));
        }
        position = start + width;
        Some(Ok(unit))
    })
}

pub fn encode_mutf8(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for unit in s.encode_utf16() {
        match unit {
            1..=0x7f => out.push(unit as u8),
            0..=0x7ff => out.extend([0xc0 | (unit >> 6) as u8, 0x80 | (unit & 0x3f) as u8]),
            _ => out.extend([
                0xe0 | (unit >> 12) as u8,
                0x80 | ((unit >> 6) & 0x3f) as u8,
                0x80 | (unit & 0x3f) as u8,
            ]),
        }
    }
    out
}

pub fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// DEX string sort order applied directly to MUTF-8 payloads, so surrogate
/// units compare as written rather than through a lossy scalar decode.
pub fn mutf8_compare(a: &[u8], b: &[u8]) -> Ordering {
    mutf8_units(a).cmp(mutf8_units(b))
}

/// The DEX sort order of two MUTF-8 payloads, each ending at a NUL byte or the
/// end of its slice, when it follows from a common ASCII prefix: there each byte
/// is one code unit. `None` once either side reaches a non-ASCII byte.
pub fn ascii_order(a: &[u8], b: &[u8]) -> Option<Ordering> {
    let unit = |payload: &[u8], at: usize| payload.get(at).copied().filter(|&byte| byte != 0);
    let mut at = 0;
    loop {
        let (left, right) = (unit(a, at), unit(b, at));
        if left.max(right).is_some_and(|byte| byte >= 0x80) {
            return None;
        }
        if left != right || left.is_none() {
            return Some(left.cmp(&right));
        }
        at += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Validation;

    #[test]
    fn strict_mutf8_rejects_overlong_and_astral_but_accepts_nul() {
        let strict = ParseOptions {
            mutf8: Validation::Strict,
            ..ParseOptions::default()
        };
        assert_eq!(
            decode_mutf8_with_opts(&[0xc0, 0x80], 0, strict).unwrap(),
            "\0"
        );
        for bad in [
            &[0xc0, 0x81][..],
            &[0xc1, 0xbf][..],
            &[0xe0, 0x80, 0x80][..],
            &[0xe0, 0x9f, 0xbf][..],
            &[0xf0, 0x90, 0x80, 0x80][..],
        ] {
            assert!(decode_mutf8_with_opts(bad, 0, strict).is_err(), "{bad:?}");
        }
    }
}
