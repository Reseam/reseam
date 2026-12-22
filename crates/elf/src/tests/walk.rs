// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! AArch64 libraries without an unwind table, whose functions are found by walking the code.

use pretty_assertions::assert_eq;

use super::{editor, function, pattern_at};
use crate::InstructionSet::A64;
use crate::{ElfError, Function, Query};

/// Built with NDK 29: `clang --target=aarch64-linux-android21 -shared -nostartfiles walk.S`, then
/// `llvm-strip`.
const WALK: &[u8] = include_bytes!("../../fixtures/walk.so");

fn find(library: &[u8], text: &str) -> crate::Result<Function> {
    editor(library).find_function(&Query {
        strings: &[text],
        ..Query::default()
    })
}

#[test]
fn a_string_leads_to_the_function_that_reaches_it() {
    let switch = function(0x478, 0x54, A64);
    let cases = [
        ("first case", switch),
        ("second case", switch),
        ("third case", switch),
        ("loop body", function(0x4cc, 0x1c, A64)),
        ("tail called", function(0x504, 0xc, A64)),
        ("fails", function(0x510, 0x10, A64)),
        (
            "calls a function that never returns",
            function(0x520, 0x10, A64),
        ),
        ("between shared frame code", function(0x53c, 0x20, A64)),
        ("before an unbounded switch", function(0x574, 0x28, A64)),
        ("after a moved instruction", function(0x5ac, 0x14, A64)),
        ("called through a table", function(0x5c0, 0xc, A64)),
        ("interprets", function(0x5cc, 0x1c, A64)),
    ];
    for (text, expected) in cases {
        assert_eq!(find(WALK, text).expect("one match"), expected, "{text}");
    }
}

/// An edit writes at the start of the function a lookup returns, so code the walk cannot place
/// has to match nothing.
#[test]
fn code_no_function_is_known_to_reach_matches_nothing() {
    let cases = [
        ("nothing leads here", 0x4f8),
        ("nothing leads here either", 0x530),
        ("case of an unbounded switch", 0x59c),
        ("label of an interpreter", 0x5e8),
    ];
    for (text, address) in cases {
        let code = [pattern_at(WALK, address, 8)];
        let queries = [
            Query {
                strings: &[text],
                ..Query::default()
            },
            Query {
                patterns: &code,
                ..Query::default()
            },
        ];
        for query in queries {
            match editor(WALK).find_function(&query) {
                Err(ElfError::Match {
                    count: 0, unplaced, ..
                }) => assert_eq!(unplaced, query.patterns.len(), "{query}"),
                other => panic!("{query} found {other:?}"),
            }
        }
    }
}

/// `pointed` is only reached through a relocated pointer. The packed and RELR builds add
/// `-Wl,--pack-dyn-relocs=android` and `-Wl,--pack-dyn-relocs=relr -Wl,--use-android-relr-tags`.
#[test]
fn finds_functions_through_every_relocation_form() {
    let cases: &[(&[u8], u64)] = &[
        (WALK, 0x5c0),
        (include_bytes!("../../fixtures/walk-packed.so"), 0x590),
        (include_bytes!("../../fixtures/walk-relr.so"), 0x588),
    ];
    for &(library, address) in cases {
        assert_eq!(
            find(library, "called through a table").expect("one match"),
            function(address, 0xc, A64)
        );
    }
}
