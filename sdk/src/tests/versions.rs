// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use reseam_model::{
    AppVersion, Compatibility, CompatiblePackage, PatchMetadata, VersionChoice, VersionsRequest,
};

use super::{metadata, spec};
use crate::versions;

fn patch(bundle: &str, id: &str, versions: &[&str], codes: &[i32]) -> PatchMetadata {
    let mut spec = spec(id, Some(&[]));
    spec.bundle = bundle.to_owned();
    spec.compatibility = Compatibility::Packages {
        packages: vec![CompatiblePackage {
            package: "com.example".to_owned(),
            versions: versions.iter().map(|&v| v.to_owned()).collect(),
            version_codes: codes.to_vec(),
        }],
    };
    metadata(spec, "1")
}

fn version(name: &str, code: Option<i32>) -> AppVersion {
    AppVersion {
        name: Some(name.to_owned()),
        code,
    }
}

#[test]
fn versions_rank_what_the_preferred_bundles_take_first() {
    let patches = vec![
        patch("official", "a", &["2.0 - Stable"], &[200]),
        patch("official", "b", &["2.0 - Stable"], &[200]),
        patch("official", "c", &["1.0"], &[]),
        patch("community", "d", &["3.0"], &[]),
        patch("community", "e", &[], &[]),
    ];
    let ranked = |preferred: &[&str]| {
        versions(&VersionsRequest {
            patches: patches.clone(),
            package: "com.example".to_owned(),
            preferred_bundles: preferred.iter().map(|&b| b.to_owned()).collect(),
        })
    };
    let choice = |version, patches, bundles: &[&str]| VersionChoice {
        version,
        patches,
        bundles: bundles.iter().map(|&b| b.to_owned()).collect(),
    };
    assert_eq!(
        ranked(&["official"]),
        vec![
            choice(
                Some(version("2.0 - Stable", Some(200))),
                3,
                &["official", "community"]
            ),
            choice(Some(version("1.0", None)), 2, &["official", "community"]),
            choice(Some(version("3.0", None)), 2, &["community"]),
            choice(None, 1, &["community"]),
        ],
    );
    let names = |preferred: &[&str]| -> Vec<Option<String>> {
        ranked(preferred)
            .into_iter()
            .map(|choice| choice.version.and_then(|version| version.name))
            .collect()
    };
    assert_eq!(
        names(&["community"])[0].as_deref(),
        Some("3.0"),
        "a preferred patch for any version does not lift every version",
    );
    assert_eq!(
        names(&[]),
        [Some("2.0 - Stable"), Some("3.0"), Some("1.0"), None].map(|name| name.map(str::to_owned)),
        "without preferred bundles, patch counts and then newer versions rank first",
    );
}
