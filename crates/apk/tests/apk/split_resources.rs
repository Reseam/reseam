// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Resource ids across a base APK and its splits, whose tables the platform merges.

use crate::common::TestResult;
use crate::common::session::{Session, lazy};
use crate::common::tables::{config, make_test_arsc, package, res_type, simple, strings};
use reseam_apk::{ResValue, ResourceTable};

#[test]
fn new_entries_take_ids_no_other_component_uses() -> TestResult {
    let only_in_split = Some(simple(2, ResValue::STRING, 0));
    let split = ResourceTable::new(
        strings(&["Nur hier"]),
        vec![package(
            "com.example.test",
            &["string"],
            &["hello", "world", "only_in_split"],
            [res_type(
                1,
                config(Some(b"de"), 0),
                [None, None, only_in_split],
            )],
        )],
    );
    let Session { dir: _dir, mut apk } = Session::split(
        &[("resources.arsc", &make_test_arsc().serialize()?)],
        &[("resources.arsc", &split.serialize()?)],
        lazy(),
    );
    let value = ResValue::string(0);
    let base = apk.resources_mut(0)?.expect("base table");
    assert_eq!(
        base.add_resource("string", "added", value)?,
        Some(0x7f01_0003)
    );
    let in_split = apk.with_resource_scope(1, |scope| {
        let table = scope.expect("split table").table_mut();
        table.add_resource("string", "added_to_split", value)
    })??;
    assert_eq!(in_split, Some(0x7f01_0004));
    Ok(())
}
