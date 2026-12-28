// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::path::Path;

use reseam_dex::{AccessFlags, DexFile, DexHeader, DexVersion};
use reseam_journal::Savepoint;

use crate::context::{ExtensionSet, PatchContext};
use crate::error::{ExtensionError, PatcherError};
use crate::options::PatchOptions;
use crate::patch::PatchRef;
use crate::test_support::apk;

const COMMON: &str = "Lapp/reseam/test/Common;";
const GMS: &str = "Lapp/reseam/test/Gms;";
const OTHER: &str = "Lapp/reseam/test/Other;";

/// Bundles `one` and `two` define [`COMMON`] the same way and [`GMS`] differently;
/// bundle `three` defines [`COMMON`] as they do, beside [`OTHER`].
fn bundles(dir: &Path) -> ExtensionSet {
    let write = |name: &str, classes: &[(&str, AccessFlags)]| {
        let mut dex = DexFile::new(DexHeader::new(DexVersion::V035));
        for &(descriptor, flags) in classes {
            dex.create_class(descriptor, flags, Some("Ljava/lang/Object;"))
                .unwrap();
        }
        let (spooled, _) = reseam_dex::write_spooled(&dex, None).unwrap();
        let path = dir.join(name);
        std::io::copy(
            &mut spooled.reader(),
            &mut std::fs::File::create(&path).unwrap(),
        )
        .unwrap();
        [path]
    };
    let public = AccessFlags::PUBLIC;
    let one = write("one.dex", &[(COMMON, public), (GMS, public)]);
    let two = write(
        "two.dex",
        &[(COMMON, public), (GMS, public | AccessFlags::FINAL)],
    );
    let three = write("three.dex", &[(COMMON, public), (OTHER, public)]);
    ExtensionSet::load(&[("one", &one), ("two", &two), ("three", &three)]).unwrap()
}

fn start_patch_of(ctx: &mut PatchContext<'_>, bundle: &str) {
    let patch = PatchRef {
        bundle: bundle.to_owned(),
        id: "patch".to_owned(),
    };
    ctx.begin_patch(&patch, PatchOptions::default(), None);
}

fn copies(ctx: &PatchContext<'_>, descriptor: &str) -> usize {
    ctx.apk()
        .dex()
        .iter()
        .filter(|dex| dex.find_class_index(descriptor).is_some())
        .count()
}

#[test]
fn a_patch_links_only_its_own_bundle_extensions() {
    let dir = tempfile::tempdir().unwrap();
    let (_apk_dir, mut apk) = apk();
    let mut ctx = PatchContext::new(&mut apk, bundles(dir.path()));
    let before = ctx.apk().dex().len();
    start_patch_of(&mut ctx, "two");
    ctx.find_or_link_class(GMS).unwrap().unwrap();
    assert_eq!(
        ctx.apk().dex().len(),
        before + 1,
        "bundle one's extension must stay out"
    );
}

#[test]
fn linking_a_second_definition_of_a_class_fails() {
    let dir = tempfile::tempdir().unwrap();
    let (_apk_dir, mut apk) = apk();
    let mut ctx = PatchContext::new(&mut apk, bundles(dir.path()));
    start_patch_of(&mut ctx, "one");
    ctx.find_or_link_class(COMMON).unwrap().unwrap();
    start_patch_of(&mut ctx, "two");
    let error = ctx.find_or_link_class(GMS).unwrap_err();
    assert!(
        matches!(
            &error,
            PatcherError::Extension {
                file,
                reason: ExtensionError::Conflict { descriptor, other },
            } if file == "two/two.dex" && descriptor == GMS && other == "one/one.dex"
        ),
        "{error}"
    );
}

#[test]
fn a_class_bundles_share_is_linked_once_and_back_after_a_rollback() {
    let dir = tempfile::tempdir().unwrap();
    let (_apk_dir, mut apk) = apk();
    let mut ctx = PatchContext::new(&mut apk, bundles(dir.path()));
    ctx.open_savepoint(Savepoint::FIRST);
    start_patch_of(&mut ctx, "two");
    ctx.find_or_link_class(GMS).unwrap().unwrap();
    start_patch_of(&mut ctx, "three");
    ctx.find_or_link_class(OTHER).unwrap().unwrap();
    assert_eq!(copies(&ctx, COMMON), 1);

    ctx.rollback_to(Savepoint::FIRST);
    ctx.find_or_link_class(OTHER).unwrap().unwrap();
    assert_eq!(
        copies(&ctx, COMMON),
        1,
        "bundle three's extension must link whole once bundle two's is gone"
    );
}
