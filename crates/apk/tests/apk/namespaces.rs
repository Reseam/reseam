// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Namespaces declared on a document after it was parsed.

use crate::common::TestResult;
use crate::common::table_bytes::chunk_ranges;
use reseam_apk::axml::{self, AxmlDocument};

#[test]
fn a_namespace_declared_on_a_parsed_document_follows_its_pools() -> TestResult {
    let source = r#"<View xmlns:android="http://schemas.android.com/apk/res/android" android:visibility="gone" />"#;
    let mut doc = AxmlDocument::parse(&axml::build_document(source, None)?.serialize()?)?;
    doc.declare_namespace("app", axml::APP_NS)?;
    let edited = doc.serialize()?;
    let kinds: Vec<u16> = chunk_ranges(&edited, 8..edited.len())
        .into_iter()
        .map(|(kind, _)| kind)
        .collect();
    assert_eq!(
        kinds,
        [
            0x0001, 0x0180, 0x0100, 0x0100, 0x0102, 0x0103, 0x0101, 0x0101
        ]
    );
    assert_eq!(
        AxmlDocument::parse(&edited)?.to_xml(None)?,
        r#"<?xml version="1.0" encoding="utf-8"?>
<View xmlns:app="http://schemas.android.com/apk/res-auto" xmlns:android="http://schemas.android.com/apk/res/android" android:visibility="gone" />
"#
    );
    Ok(())
}
