// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tables holding several packages, as an APK merged from its splits does: the app's own, 0x7f,
//! and one for each feature module, in any order.

use crate::common::TestResult;
use crate::common::tables::*;
use reseam_apk::resources::{AttrFormats, ResPackage};
use reseam_apk::{ResValue, ResourceTable};

const FEATURE: u32 = 0x50;
const APP: u32 = 0x7f;
const OTHER_FEATURE: u32 = 0x80;

fn strings_package(id: u32, name: &str, keys: &[&str]) -> ResPackage {
    let entries = (0..keys.len() as u32).map(|key| Some(simple(key, ResValue::STRING, key)));
    package_at(
        id,
        name,
        &["string"],
        keys,
        [res_type(1, config(None, 0), entries)],
    )
}

/// The same three packages with the app's first, between the others and last.
fn merged_tables() -> Vec<ResourceTable> {
    let app = || strings_package(APP, "com.example", &["title", "shared"]);
    let feature = || strings_package(FEATURE, "com.example.feature", &["shared", "feature"]);
    let other = || strings_package(OTHER_FEATURE, "com.example.other", &["other"]);
    [
        vec![app(), feature(), other()],
        vec![feature(), app(), other()],
        vec![other(), feature(), app()],
    ]
    .into_iter()
    .map(|packages| ResourceTable::new(test_strings(), packages))
    .collect()
}

fn name_of(table: &ResourceTable, id: u32) -> String {
    table
        .packages()
        .iter()
        .find(|package| package.id() == id)
        .expect("fixture package")
        .name()
}

#[test]
fn names_resolve_in_the_app_s_package_first() -> TestResult {
    for table in merged_tables() {
        let ids = [
            ("title", Some(0x7f01_0000)),
            ("shared", Some(0x7f01_0001)),
            ("feature", Some(0x5001_0001)),
            ("other", Some(0x8001_0000)),
            ("missing", None),
        ];
        for (name, id) in ids {
            assert_eq!(table.find_resource_id("string", name)?, id, "{name}");
        }
        assert_eq!(
            table.resource_names("string")?,
            ["shared", "feature", "title", "other"]
        );
        assert!(table.resource_names("layout")?.is_empty());
    }
    Ok(())
}

#[test]
fn an_entry_is_replaced_in_its_package_and_added_to_the_app_s() -> TestResult {
    for mut table in merged_tables() {
        let text = table.add_global_string("Edited");
        let cases = [
            ("title", 0x7f01_0000),
            ("shared", 0x7f01_0001),
            ("feature", 0x5001_0001),
            ("other", 0x8001_0000),
            ("new", 0x7f01_0002),
        ];
        for (name, id) in cases {
            let added = table.add_resource("string", name, ResValue::string(text))?;
            assert_eq!(added, Some(id), "{name}");
        }
        let table = round_trip(&table);
        for (name, id) in cases {
            assert_eq!(table.find_resource_id("string", name)?, Some(id), "{name}");
            assert_eq!(table.string_value(name)?.as_deref(), Some("Edited"));
        }
        // The feature module's `shared` is another resource, which nothing edited.
        assert_eq!(
            table.string_value_by_id(0x5001_0000)?.as_deref(),
            Some("Hello")
        );
    }
    Ok(())
}

#[test]
fn a_new_type_an_id_and_an_attribute_land_in_the_app_s_package() -> TestResult {
    for mut table in merged_tables() {
        assert_eq!(table.ensure_id("button")?, Some(0x7f02_0000));
        assert_eq!(table.add_attr("accent", AttrFormats::COLOR)?, 0x7f03_0000);
        let file = table.add_file_resource("layout", "row", "res/layout/row.xml", "")?;
        assert_eq!(file, 0x7f04_0000);
        assert_eq!(round_trip(&table).ensure_id("button")?, Some(0x7f02_0000));
    }
    Ok(())
}

#[test]
fn a_fixed_id_picks_the_package() -> TestResult {
    for mut table in merged_tables() {
        let value = ResValue::int(1);
        for id in [0x7f01_0004, 0x5001_0004] {
            let name = format!("fixed_{id:x}");
            assert_eq!(
                table.add_resource_at("string", &name, value, "", id)?,
                id,
                "{name}"
            );
        }
        for (name, id) in [
            ("title", 0x7f01_0001),
            ("new", 0x7f01_0000),
            ("new", 0x7e01_0000),
        ] {
            let refused = table.add_resource_at("string", name, value, "", id);
            assert!(refused.is_err(), "{name} at {id:#x}");
        }
    }
    Ok(())
}

#[test]
fn renaming_the_package_renames_the_app_s() -> TestResult {
    for mut table in merged_tables() {
        table.set_package_name("com.example.clone")?;
        let table = round_trip(&table);
        assert_eq!(name_of(&table, APP), "com.example.clone");
        assert_eq!(name_of(&table, FEATURE), "com.example.feature");
        assert_eq!(name_of(&table, OTHER_FEATURE), "com.example.other");
    }
    Ok(())
}

/// A feature module's split has only the module's package.
#[test]
fn a_table_without_the_app_s_package_edits_its_own() -> TestResult {
    let package = strings_package(OTHER_FEATURE, "com.example.other", &["other"]);
    let mut table = ResourceTable::new(test_strings(), vec![package]);
    let added = table.add_resource("string", "new", ResValue::string(0))?;
    assert_eq!(added, Some(0x8001_0001));
    assert_eq!(table.resource_names("string")?, ["other", "new"]);
    table.set_package_name("com.example.clone")?;
    assert_eq!(name_of(&table, OTHER_FEATURE), "com.example.clone");
    Ok(())
}
