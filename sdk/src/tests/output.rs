// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::path::Path;

use reseam_apk::{ContainerFormat, Extraction, ScratchDir};
use reseam_model::{PatchArtifact, PatchOutput, Problem, SigningIdentity};

use super::{apk, apk_metadata, publish, stage};
use crate::apk::OpenedApk;
use crate::output::resolve_output;
use reseam_fixtures::zip;

#[test]
fn containers_and_plain_apks_use_the_same_output_pipeline() {
    let tmp = ScratchDir::new("sdk-output-test").unwrap();
    let base = apk("");
    let split = apk(r#"split="config.en""#);
    for count in [1, 2] {
        for (extension, metadata) in [
            ("apkm", None),
            (
                "xapk",
                Some(br#"{"xapk_version":2,"package_name":"com.example.test"}"#.as_slice()),
            ),
            (
                "apk",
                Some(br#"{"xapk_version":2,"package_name":"com.example.test"}"#.as_slice()),
            ),
        ] {
            let mut entries = vec![("base.apk", base.as_slice())];
            if count == 2 {
                entries.push(("config.en.apk", split.as_slice()));
            }
            if let Some(metadata) = metadata {
                entries.push(("manifest.json", metadata));
            }
            let input = tmp.path().join(format!("input-{count}.{extension}"));
            std::fs::write(&input, zip(&entries)).unwrap();
            let metadata = apk_metadata(&input, &[]).unwrap();
            assert_eq!(metadata.application_label.as_deref(), Some("Example"));
            assert_eq!(metadata.component_count, count);
            assert_eq!(
                metadata.bundle_kind,
                Some(if extension == "apkm" {
                    ContainerFormat::Apkm
                } else {
                    ContainerFormat::Xapk
                })
            );
            let destination = tmp.path().join(format!("output-{count}-{extension}"));
            let opened = OpenedApk::open(&input, &[], &[], Extraction::All).unwrap();
            let output = resolve_output(
                &PatchOutput::Auto {
                    path: destination.display().to_string(),
                },
                opened.apk.components().len(),
            )
            .unwrap();
            let extracted = opened.apk.base().path().to_path_buf();
            publish(opened.apk, &output, None).unwrap();
            assert!(!extracted.exists());
            match output {
                PatchArtifact::SingleFile { path } => {
                    let path = Path::new(&path);
                    assert_eq!(apk_metadata(path, &[]).unwrap().component_count, 1);
                }
                PatchArtifact::SplitDir { path } => {
                    let path = Path::new(&path);
                    let metadata =
                        apk_metadata(&path.join("base.apk"), &[path.join("config.en.apk")])
                            .unwrap();
                    assert_eq!(metadata.component_count, 2);
                }
                PatchArtifact::SplitArchive { .. } => {
                    unreachable!("automatic output is a file or a folder")
                }
            }
        }
    }
    let input = tmp.path().join("plain.apk");
    std::fs::write(&input, base).unwrap();
    let opened = OpenedApk::open(&input, &[], &[], Extraction::All).unwrap();
    assert!(opened.bundle.is_none());
    let destination = tmp.path().join("chosen-directory");
    let output = resolve_output(
        &PatchOutput::SplitDir {
            path: destination.display().to_string(),
        },
        1,
    )
    .unwrap();
    publish(opened.apk, &output, None).unwrap();
    assert!(destination.join("plain.apk").is_file());
}

#[test]
fn split_archive_output_opens_again_as_the_same_split_app() {
    let tmp = ScratchDir::new("sdk-split-archive").unwrap();
    let input = tmp.path().join("input.apkm");
    std::fs::write(
        &input,
        zip(&[
            ("base.apk", apk("").as_slice()),
            ("config.en.apk", apk(r#"split="config.en""#).as_slice()),
        ]),
    )
    .unwrap();
    let destination = tmp.path().join("patched.apks");
    let opened = OpenedApk::open(&input, &[], &[], Extraction::All).unwrap();
    let output = resolve_output(
        &PatchOutput::SplitArchive {
            path: destination.display().to_string(),
        },
        opened.apk.components().len(),
    )
    .unwrap();
    publish(opened.apk, &output, None).unwrap();
    let metadata = apk_metadata(&destination, &[]).unwrap();
    assert_eq!(metadata.bundle_kind, Some(ContainerFormat::Apks));
    assert_eq!(metadata.split_names, vec!["config.en".to_owned()]);
}

#[test]
fn output_keeps_the_source_signing_block_pairs_that_are_not_signatures() {
    let tmp = ScratchDir::new("sdk-signing-block").unwrap();
    let input = tmp.path().join("input.apk");
    std::fs::write(
        &input,
        reseam_fixtures::with_signing_block(
            &apk(""),
            &[(0x7109_871a, b"stale v2"), (0x2146_444e, b"frosting")],
        ),
    )
    .unwrap();
    let destination = tmp.path().join("output.apk");
    let opened = OpenedApk::open(&input, &[], &[], Extraction::All).unwrap();
    let output = PatchArtifact::SingleFile {
        path: destination.display().to_string(),
    };
    publish(opened.apk, &output, None).unwrap();
    let signed = std::fs::read(&destination).unwrap();
    let contains = |value: &[u8]| signed.windows(value.len()).any(|window| window == value);
    assert!(contains(b"frosting"));
    assert!(!contains(b"stale v2"));
    let key = reseam_sign::SigningKey::load_or_generate(
        &destination.with_extension("pk8"),
        &destination.with_extension("der"),
    )
    .unwrap();
    assert_eq!(
        reseam_sign::signer_certificates(&signed).unwrap(),
        [key.certificate_der()]
    );
}

#[test]
fn invalid_artifact_targets_preserve_outputs_and_signing_identity() {
    let tmp = ScratchDir::new("sdk-publication").unwrap();
    let base = tmp.path().join("base.apk");
    let split = tmp.path().join("split.apk");
    std::fs::write(&base, apk("")).unwrap();
    std::fs::write(&split, apk(r#"split="config.en""#)).unwrap();
    for blocked in ["base.apk", "split.apk"] {
        let dir = tmp.path().join(blocked.trim_end_matches(".apk"));
        std::fs::create_dir(&dir).unwrap();
        let prior = dir.join(if blocked == "base.apk" {
            "split.apk"
        } else {
            "base.apk"
        });
        std::fs::write(&prior, b"prior output").unwrap();
        std::fs::create_dir(dir.join(blocked)).unwrap();
        let opened =
            OpenedApk::open(&base, std::slice::from_ref(&split), &[], Extraction::All).unwrap();
        let output = PatchArtifact::SplitDir {
            path: dir.display().to_string(),
        };
        assert!(publish(opened.apk, &output, None).is_err());
        assert_eq!(std::fs::read(&prior).unwrap(), b"prior output");
        assert!(dir.join(blocked).is_dir());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    }
    for extension in ["pk8", "der"] {
        let path = tmp.path().join(format!("identity.{extension}"));
        let opened = OpenedApk::open(&base, &[], &[], Extraction::All).unwrap();
        let output = PatchArtifact::SingleFile {
            path: path.display().to_string(),
        };
        assert!(publish(opened.apk, &output, None).is_err());
        assert!(!path.exists());
    }
    #[cfg(unix)]
    {
        let destination = tmp.path().join("existing.apk");
        let cert = tmp.path().join("existing.der");
        reseam_sign::SigningKey::load_or_generate(&destination, &cert).unwrap();
        let original_key = std::fs::read(&destination).unwrap();
        let alias = tmp.path().join("key-alias.pk8");
        std::os::unix::fs::symlink(&destination, &alias).unwrap();
        let opened = OpenedApk::open(&base, &[], &[], Extraction::All).unwrap();
        let output = PatchArtifact::SingleFile {
            path: destination.display().to_string(),
        };
        let signing = SigningIdentity::Files {
            key: alias.display().to_string(),
            cert: cert.display().to_string(),
        };
        assert!(publish(opened.apk, &output, Some(&signing)).is_err());
        assert_eq!(std::fs::read(destination).unwrap(), original_key);
    }
}

#[test]
fn output_selection_honors_component_counts_and_explicit_destinations() {
    let path = "out/com.example.app.reseamed";
    let file = |path: &str| Some(PatchArtifact::SingleFile { path: path.into() });
    let directory = || Some(PatchArtifact::SplitDir { path: path.into() });
    for (kind, expected) in [
        ("auto", [file(&format!("{path}.apk")), directory()]),
        ("split_dir", [directory(), directory()]),
        ("single_file", [file(path), None]),
    ] {
        let output: PatchOutput =
            serde_json::from_value(serde_json::json!({"kind": kind, "path": path})).unwrap();
        for (count, expected) in [1, 2].into_iter().zip(expected) {
            let actual = resolve_output(&output, count);
            if let Some(expected) = expected {
                assert_eq!(actual.unwrap(), expected);
            } else {
                assert!(matches!(
                    actual,
                    Err(crate::HostError::Problem(
                        Problem::SingleFileComponents { .. }
                    ))
                ));
            }
        }
    }
}

#[test]
fn written_apks_go_by_the_component_names_of_the_opened_app() {
    let tmp = ScratchDir::new("sdk-written-names").unwrap();
    let input = tmp.path().join("Example-1.0.apk");
    let split = tmp.path().join("Example-1.0-en.apk");
    std::fs::write(&input, apk("")).unwrap();
    std::fs::write(&split, apk(r#"split="config.en""#)).unwrap();
    for splits in [vec![], vec![split]] {
        let opened = OpenedApk::open(&input, &splits, &[], Extraction::All).unwrap();
        let names: Vec<String> = opened
            .apk
            .components()
            .iter()
            .map(|component| component.name().to_owned())
            .collect();
        let output = PatchArtifact::SplitDir {
            path: tmp.path().join("output").display().to_string(),
        };
        let written = stage(opened.apk, &output).unwrap().written();
        assert_eq!(written.component_names().collect::<Vec<_>>(), names);
        assert_eq!(
            written.path(Some("base")).unwrap(),
            written.path(None).unwrap()
        );
    }
}
