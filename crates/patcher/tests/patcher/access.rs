// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::common::apks::open_dex_apk;
use crate::common::bundles::{apply, loaded_test_bundle};
use crate::common::code::dex_bytes;
use reseam_dex::{
    AccessFlags, CodeItem, DexFile, DexHeader, DexVersion, EncodedField, EncodedMethod, Instruction,
};
use reseam_patcher::Patch;
use reseam_patcher::context::{ExtensionSet, PatchContext};
use reseam_patcher::engine::{PatchSelection, PatchStatus};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SHIELD: &str = "Lcom/example/Shield;";
const GUARDED: &str = "Lapp/reseam/test/Guarded;";

fn returns_void() -> Arc<CodeItem> {
    Arc::new(CodeItem::new(0, 0, 0, vec![Instruction::ReturnVoid]).unwrap())
}

/// An app class with a protected field and method, and the public `entry` the patches hook. Like
/// many app classes it implements a platform interface, so its own ancestry is not all readable.
fn shield_app() -> Vec<u8> {
    let mut dex = DexFile::new(DexHeader::new(DexVersion::V035));
    let class = dex
        .create_class(SHIELD, AccessFlags::PUBLIC, Some("Ljava/lang/Object;"))
        .unwrap();
    let listener = dex
        .intern_type("Ljava/beans/PropertyChangeListener;")
        .unwrap();
    let guarded = dex.intern_field(SHIELD, "guarded", "I").unwrap();
    let [entry, shielded] =
        ["entry", "shielded"].map(|name| dex.intern_method(SHIELD, name, "()V").unwrap());
    let class = dex.class_mut(class).unwrap();
    class.interfaces.push(listener);
    class.add_static_field(EncodedField {
        field: guarded,
        access_flags: AccessFlags::PROTECTED | AccessFlags::STATIC,
    });
    for (method, access) in [
        (entry, AccessFlags::PUBLIC),
        (shielded, AccessFlags::PROTECTED),
    ] {
        class.add_method(EncodedMethod {
            method,
            access_flags: access | AccessFlags::STATIC,
            code: Some(returns_void()),
        });
    }
    dex_bytes(&dex)
}

/// The extension as Kotlin compiles `Guarded`, extending `superclass`.
fn guarded_extension(dir: &Path, superclass: &str) -> PathBuf {
    let mut dex = DexFile::new(DexHeader::new(DexVersion::V035));
    let class = dex
        .create_class(GUARDED, AccessFlags::PUBLIC, Some(superclass))
        .unwrap();
    let read_field = dex.intern_method(GUARDED, "readField", "()I").unwrap();
    let call_method = dex.intern_method(GUARDED, "callMethod", "()V").unwrap();
    let class = dex.class_mut(class).unwrap();
    for method in [read_field, call_method] {
        class.add_method(EncodedMethod {
            method,
            access_flags: AccessFlags::PUBLIC | AccessFlags::STATIC | AccessFlags::NATIVE,
            code: None,
        });
    }
    let path = dir.join("guarded.dex");
    std::fs::write(&path, dex_bytes(&dex)).unwrap();
    path
}

#[test]
fn protected_members_are_reachable_only_from_subclasses() {
    let bundle = loaded_test_bundle();
    let patches: Vec<&Patch> = bundle.patches().iter().collect();
    let app = shield_app();
    // An Android superclass leaves the ancestry unread, yet no Android class extends an app class.
    for (superclass, reachable) in [
        ("Ljava/lang/Object;", false),
        ("Landroid/app/Activity;", false),
        (SHIELD, true),
    ] {
        for (name, id) in [
            ("protected-field-read", "protectedFieldRead"),
            ("protected-method-call", "protectedMethodCall"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let extension = guarded_extension(dir.path(), superclass);
            let (_apk_dir, mut apk) = open_dex_apk(&[&app]);
            let results = apply(
                &mut PatchContext::new(&mut apk, ExtensionSet::load(&[extension]).unwrap()),
                &patches,
                &PatchSelection {
                    enable: vec![name.to_owned()],
                    ..Default::default()
                },
            )
            .unwrap();
            let status = &results
                .iter()
                .find(|result| result.patch.id.ends_with(id))
                .unwrap()
                .status;
            match status {
                PatchStatus::Applied => assert!(reachable, "{name} from {superclass} applied"),
                PatchStatus::Failed { reason } => assert!(
                    !reachable && reason.contains("is protected"),
                    "{name} from {superclass}: {reason}"
                ),
                other => panic!("{name} from {superclass}: {other:?}"),
            }
        }
    }
}
