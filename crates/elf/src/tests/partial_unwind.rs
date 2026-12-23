// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `fixtures/partial-unwind.c`, whose unwind table covers only part of the code.

use pretty_assertions::assert_eq;

use super::{editor, function, pattern_at};
use crate::InstructionSet::{A64, T32};
use crate::{ElfError, Function, Query};

/// Built with NDK 29: `clang --target=aarch64-linux-android21 -O2 -fPIC -shared
/// partial-unwind.c`, then `llvm-strip`.
const AARCH64: &[u8] = include_bytes!("../../fixtures/partial-unwind.so");

const RECORDED: Function = function(0x650, 0x38, A64);
const LEFT_OUT: Function = function(0x6d8, 0x38, A64);
const LEFT_OUT_TOO: Function = function(0x688, 0x30, A64);
const LEFT_OUT_LAST: Function = function(0x6b8, 0x20, A64);

/// Built with NDK 29 and the flags the NDK passes for armeabi-v7a: `clang
/// --target=armv7a-linux-androideabi21 -mthumb -funwind-tables -ffunction-sections
/// -fdata-sections -O2 -fPIC -shared partial-unwind.c`, then `llvm-strip`.
const ARM: &[u8] = include_bytes!("../../fixtures/partial-unwind-arm.so");

fn find(library: &[u8], text: &str, nth: Option<usize>) -> crate::Result<Function> {
    editor(library).find_function(&Query {
        strings: &[text],
        nth,
        ..Query::default()
    })
}

#[test]
fn finds_functions_the_table_leaves_out() {
    let cases = [
        ("only in the one left out", None, LEFT_OUT),
        ("in two left out", Some(0), LEFT_OUT_TOO),
        ("in two left out", Some(1), LEFT_OUT_LAST),
    ];
    for (text, nth, expected) in cases {
        assert_eq!(
            find(AARCH64, text, nth).expect("one match"),
            expected,
            "{text}"
        );
    }
    let code = [pattern_at(AARCH64, LEFT_OUT.address, 12)];
    let by_code = Query {
        patterns: &code,
        ..Query::default()
    };
    assert_eq!(
        editor(AARCH64).find_function(&by_code).expect("one match"),
        LEFT_OUT
    );
}

/// Released patches count matches in the functions the table records.
#[test]
fn a_query_the_table_answers_keeps_its_answer() {
    for nth in [None, Some(0)] {
        assert_eq!(find(AARCH64, "in both", nth).expect("one match"), RECORDED);
    }
    assert_eq!(
        find(AARCH64, "in both", Some(1)).expect("second match"),
        LEFT_OUT
    );
}

#[test]
fn reports_every_match_when_the_walk_has_no_answer() {
    for nth in [None, Some(2)] {
        assert!(matches!(
            find(AARCH64, "in two left out", nth),
            Err(ElfError::Match { count: 2, .. })
        ));
    }
}

#[test]
fn a_32_bit_library_finds_functions_that_cannot_unwind() {
    let recorded = function(0x450, 0x1a, T32);
    let left_out = function(0x4a4, 0x1a, T32);
    let cases = [
        ("only in the recorded one", None, recorded),
        ("only in the one left out", None, left_out),
        ("in both", Some(0), recorded),
        ("in both", Some(1), left_out),
    ];
    for (text, nth, expected) in cases {
        assert_eq!(find(ARM, text, nth).expect("one match"), expected, "{text}");
    }
}
