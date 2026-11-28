// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use reseam_apk::AxmlDocument;
use reseam_apk::axml::android_attrs::{
    ATTR_AUTHORITIES, ATTR_EXPORTED, ATTR_INIT_ORDER, ATTR_NAME,
};
use reseam_dex::{DexFile, DexHeader, DexVersion};
use reseam_patcher::context::{ExtensionSet, PatchContext};
use reseam_patcher::engine::{Delivery, PatchSelection};

use crate::common::apks::{
    entry, manifest_with_application, open_dex_apk, open_split_test_apk_with,
};
use crate::common::bundles::apply_as;
use crate::common::code::{dex_bytes, invoked_by, read_method, written_dex};
use crate::common::dex;

const REPORTER: &str = "Lapp/reseam/runtime/CrashReports;";

fn run(apk: &mut reseam_apk::ApkFile, delivery: Delivery) {
    apply_as(
        &mut PatchContext::new(apk, ExtensionSet::app_runtime()),
        &[],
        &PatchSelection::default(),
        delivery,
    )
    .unwrap();
}

fn manifest(apk: &mut reseam_apk::ApkFile) -> AxmlDocument {
    AxmlDocument::parse(&entry(apk, 0, "AndroidManifest.xml").unwrap()).unwrap()
}

fn defines_reporter(apk: &reseam_apk::ApkFile) -> bool {
    (0..apk.dex().len())
        .any(|index| read_method(&written_dex(apk, index), REPORTER, "onCreate").is_some())
}

#[test]
fn an_installed_app_declares_the_reporter_and_sees_manager() {
    let (_apk_dir, mut apk) = open_split_test_apk_with(
        &manifest_with_application("com.example.App"),
        &[dex!("entry_app"), dex!("entry_base")],
    );
    run(&mut apk, Delivery::Install);

    let written = manifest(&mut apk);
    let provider = written
        .find_element_with_attr("provider", ATTR_NAME, "app.reseam.runtime.CrashReports")
        .expect("the reporter is declared");
    let attribute = |id| written.attribute(provider, id).unwrap().value();
    assert_eq!(
        written
            .attribute_string(written.attribute(provider, ATTR_AUTHORITIES).unwrap())
            .as_deref(),
        Some("com.example.test.reseam.crashes")
    );
    assert_eq!(attribute(ATTR_EXPORTED).as_bool(), Some(false));
    assert_eq!(attribute(ATTR_INIT_ORDER).as_signed_int(), Some(i32::MAX));
    let query = written
        .find_element_with_attr("provider", ATTR_AUTHORITIES, "app.reseam.manager.crashes")
        .expect("Manager's provider is queried");
    assert_eq!(
        written
            .element_name(reseam_apk::axml::parent(written.events(), query).unwrap())
            .as_deref(),
        Some("queries")
    );
    assert!(defines_reporter(&apk));
}

#[test]
fn a_mount_starts_the_reporter_first_on_app_entry_and_keeps_the_manifest() {
    for application in [true, false] {
        let (_apk_dir, mut apk) = if application {
            open_split_test_apk_with(
                &manifest_with_application("com.example.App"),
                &[dex!("entry_app"), dex!("entry_base")],
            )
        } else {
            open_dex_apk(&[&dex_bytes(&DexFile::new(DexHeader::new(DexVersion::V035)))])
        };
        let before = entry(&mut apk, 0, "AndroidManifest.xml").unwrap();
        run(&mut apk, Delivery::Mount);

        assert_eq!(entry(&mut apk, 0, "AndroidManifest.xml").unwrap(), before);
        assert_eq!(defines_reporter(&apk), application);
        if application {
            assert_eq!(
                invoked_by(&written_dex(&apk, 0), "Lapp/reseam/AppEntry;", "onCreate"),
                [format!("{REPORTER}->start")]
            );
        }
    }
}
