// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashMap;

use crate::common::apks::{SETTINGS_SCHEMA, entry, open_settings_test_apk};
use crate::common::bundles::{apply, loaded_test_bundle};
use reseam_patcher::Patch;
use reseam_patcher::context::{ExtensionSet, PatchContext};
use reseam_patcher::engine::PatchSelection;
use serde_json::{Value, json};

/// The defaults a "Settings layout" build that starts from `profile` gives the settings `keys`.
fn defaults(
    patches: &[&Patch],
    profile: Option<&str>,
    keys: &[&str],
) -> reseam_patcher::error::Result<Vec<Value>> {
    let (_dir, mut apk) = open_settings_test_apk();
    apply(
        &mut PatchContext::new(&mut apk, ExtensionSet::app_runtime()),
        patches,
        &PatchSelection {
            enable: ["Settings layout".to_owned()].into(),
            profiles: profile
                .map(|key| HashMap::from([("runtime-test-bundle".to_owned(), key.to_owned())])),
            ..Default::default()
        },
    )?;
    let schema: Value =
        serde_json::from_slice(&entry(&mut apk, 0, SETTINGS_SCHEMA).unwrap()).unwrap();
    let settings: Vec<&Value> = schema["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["settings"].as_array().unwrap())
        .chain(schema["stored"].as_array().unwrap())
        .collect();
    Ok(keys
        .iter()
        .map(|key| {
            settings
                .iter()
                .find(|setting| setting["key"] == *key)
                .unwrap()["default"]
                .clone()
        })
        .collect())
}

#[test]
fn a_profile_starts_the_settings_it_names_and_leaves_the_rest() {
    let bundle = loaded_test_bundle();
    let patches: Vec<&Patch> = bundle.patches().iter().collect();
    let keys = [
        "layout.first",
        "layout.stored",
        "layout.level",
        "layout.tint",
        "layout.second",
    ];
    assert_eq!(
        defaults(&patches, None, &keys).unwrap(),
        [
            json!(false),
            json!(""),
            json!(5.0),
            json!(0xFFFF_0000_u32),
            json!(false)
        ]
    );
    assert_eq!(
        defaults(&patches, Some("quiet"), &keys).unwrap(),
        [
            json!(true),
            json!("kept"),
            json!(8.0),
            json!(0xFF00_FF00_u32),
            json!(false)
        ],
        "shown rows, stored values, numbers and colors start from the profile"
    );
    assert_eq!(
        defaults(&patches, Some("everything_on"), &keys).unwrap(),
        [
            json!(true),
            json!(""),
            json!(5.0),
            json!(0xFFFF_0000_u32),
            json!(true)
        ],
        "the engine's profile switches every toggle on and leaves other settings"
    );
}

#[test]
fn a_profile_the_bundle_does_not_offer_fails_the_run() {
    let bundle = loaded_test_bundle();
    let patches: Vec<&Patch> = bundle.patches().iter().collect();
    let error = defaults(&patches, Some("missing"), &[])
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("bundle 'runtime-test-bundle' offers no profile 'missing' for this app"),
        "{error}"
    );
}
