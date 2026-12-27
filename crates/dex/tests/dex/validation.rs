// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::common::{self, TestResult};
use reseam_dex::ParseOptions;

#[test]
fn malformed_files_fail_to_parse() -> TestResult {
    let bytes = common::write(&common::dex())?;
    let header = reseam_dex::parse(&bytes, ParseOptions::default())?
        .header()
        .clone();
    let with_word = |at: usize, value: u32, input: &[u8]| {
        let mut corrupted = input.to_vec();
        corrupted[at..at + 4].copy_from_slice(&value.to_le_bytes());
        corrupted
    };
    let mut malformed: Vec<Vec<u8>> = [0, 8, 111, bytes.len() - 1]
        .into_iter()
        .map(|length| bytes[..length].to_vec())
        .collect();
    let mut doubled = bytes.clone();
    doubled.extend_from_slice(&bytes);
    for count_at in [0x38, 0x40, 0x48, 0x50, 0x58, 0x60] {
        malformed.push(with_word(count_at, u32::MAX, &bytes));
        malformed.push(with_word(count_at + 4, bytes.len() as u32, &doubled));
    }
    for reference_at in [
        header.type_ids_off,
        header.proto_ids_off + 4,
        header.field_ids_off + 4,
        header.method_ids_off + 4,
        header.class_defs_off,
    ] {
        malformed.push(with_word(reference_at as usize, u32::MAX, &bytes));
    }
    for input in malformed {
        assert!(reseam_dex::parse(&input, common::unchecked()).is_err());
    }
    Ok(())
}

fn strict_no_digest() -> ParseOptions {
    ParseOptions {
        checksum: reseam_dex::Verification::Skip,
        signature: reseam_dex::Verification::Skip,
        leb128: reseam_dex::Validation::Strict,
        mutf8: reseam_dex::Validation::Strict,
        ..ParseOptions::default()
    }
}

#[test]
fn invalid_map_off_and_bad_frames_or_handlers_fail_cleanly() -> TestResult {
    use reseam_dex::{
        CatchHandler, CodeItem, EncodedMethod, Instruction, TryItem, disassemble, parse,
    };
    let dex = common::dex();
    let bytes = common::write(&dex)?;
    let mut zero_map = bytes.clone();
    zero_map[0x34..0x38].copy_from_slice(&0u32.to_le_bytes());
    assert!(parse(&zero_map, strict_no_digest()).is_err());

    let map_off = u32::from_le_bytes(bytes[0x34..0x38].try_into()?);
    let mut unaligned = bytes;
    unaligned[0x34..0x38].copy_from_slice(&(map_off + 1).to_le_bytes());
    assert!(parse(&unaligned, strict_no_digest()).is_err());

    let mut code = CodeItem::new(1, 0, 0, vec![Instruction::ReturnVoid])?;
    let empty = CatchHandler {
        typed_catches: Vec::new(),
        catch_all_addr: None,
    };
    let tries = vec![TryItem {
        start_addr: 0,
        insn_count: 1,
        handler_idx: 0,
    }];
    assert!(code.set_exception_handlers(tries, vec![empty]).is_err());
    assert!(CodeItem::new(1, 2, 0, vec![Instruction::ReturnVoid]).is_err());
    assert!(!disassemble(&dex, &code)?.is_empty());

    let mut frame_dex =
        reseam_dex::DexFile::new(reseam_dex::DexHeader::new(reseam_dex::DexVersion::V039));
    let cls = frame_dex.create_class(
        "Lexample/Frame;",
        reseam_dex::AccessFlags::PUBLIC,
        Some("Ljava/lang/Object;"),
    )?;
    let method = frame_dex.intern_method("Lexample/Frame;", "run", "()V")?;
    frame_dex.class_mut(cls)?.add_method(EncodedMethod {
        method,
        access_flags: reseam_dex::AccessFlags::PUBLIC | reseam_dex::AccessFlags::STATIC,
        code: Some(std::sync::Arc::new(code)),
    });
    let mut bad_frame = common::write(&frame_dex)?;
    let code_pos = bad_frame
        .windows(18)
        .position(|w| {
            u16::from_le_bytes([w[0], w[1]]) == 1
                && u16::from_le_bytes([w[2], w[3]]) == 0
                && u32::from_le_bytes([w[12], w[13], w[14], w[15]]) == 1
                && w[16..18] == [0x0e, 0x00]
        })
        .ok_or("code_item not located")?;
    bad_frame[code_pos + 2..code_pos + 4].copy_from_slice(&2u16.to_le_bytes());
    assert!(parse(&bad_frame, strict_no_digest()).is_err());
    Ok(())
}

#[test]
fn deeply_nested_encoded_arrays_fail_cleanly() -> TestResult {
    use reseam_dex::{
        AccessFlags, DexFile, DexHeader, DexVersion, EncodedField, EncodedValue, parse,
        write_spooled,
    };
    let mut dex = DexFile::new(DexHeader::new(DexVersion::V039));
    let cls = dex.create_class(
        "Lexample/Deep;",
        AccessFlags::PUBLIC,
        Some("Ljava/lang/Object;"),
    )?;
    let field = dex.intern_field("Lexample/Deep;", "arr", "[Ljava/lang/Object;")?;
    dex.class_mut(cls)?.add_static_field(EncodedField {
        field,
        access_flags: AccessFlags::PUBLIC | AccessFlags::STATIC,
    });
    dex.class_mut(cls)?
        .static_values
        .insert(field, EncodedValue::Array(vec![EncodedValue::Int(1); 96]));

    let base = common::write(&dex)?;
    let parsed = parse(&base, ParseOptions::default())?;
    let off_at = parsed.header().class_defs_off as usize + 28;
    let static_off = u32::from_le_bytes(base[off_at..off_at + 4].try_into()?) as usize;
    let mut deep_raw = base;
    deep_raw[static_off] = 1;
    for lvl in 0..64 {
        deep_raw[static_off + 1 + lvl * 2] = 0x1c;
        deep_raw[static_off + 2 + lvl * 2] = 1;
    }
    deep_raw[static_off + 129] = 0x1e;
    assert!(parse(&deep_raw, strict_no_digest()).is_err());

    let mut nested = EncodedValue::Null;
    for _ in 0..64 {
        nested = EncodedValue::Array(vec![nested]);
    }
    let mut resident = DexFile::new(DexHeader::new(DexVersion::V039));
    let rcls = resident.create_class(
        "Lexample/Deep;",
        AccessFlags::PUBLIC,
        Some("Ljava/lang/Object;"),
    )?;
    let rf = resident.intern_field("Lexample/Deep;", "deep", "Ljava/lang/Object;")?;
    resident.class_mut(rcls)?.add_static_field(EncodedField {
        field: rf,
        access_flags: AccessFlags::PUBLIC | AccessFlags::STATIC,
    });
    resident.class_mut(rcls)?.static_values.insert(rf, nested);
    assert!(write_spooled(&resident, None).is_err());
    Ok(())
}
