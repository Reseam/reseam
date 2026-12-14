// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cmp::Reverse;

use reseam_model::{AppVersion, Compatibility, PatchSpec, VersionChoice, VersionsRequest};

/// Recommended first: most patches of the preferred bundles, then most
/// patches, then newest. Any version last.
pub fn versions(request: &VersionsRequest) -> Vec<VersionChoice> {
    let specs: Vec<&PatchSpec> = request
        .patches
        .iter()
        .map(|patch| &patch.spec)
        .filter(|spec| !spec.hidden)
        .collect();
    let mut any_version = Vec::new();
    let mut pinned: Vec<(AppVersion, Vec<&PatchSpec>)> = Vec::new();
    for &spec in &specs {
        let Compatibility::Packages { packages } = &spec.compatibility else {
            continue;
        };
        for entry in packages
            .iter()
            .filter(|entry| entry.package == request.package)
        {
            if entry.every_version() {
                any_version.push(spec);
            }
            for version in entry.app_versions() {
                match pinned
                    .iter_mut()
                    .find(|(known, _)| same_version(known, &version))
                {
                    Some((known, taking)) => {
                        known.code = known.code.or(version.code);
                        taking.push(spec);
                    }
                    None => pinned.push((version, vec![spec])),
                }
            }
        }
    }
    let universal = specs.iter().any(|spec| spec.compatibility.is_universal());
    let listed_any = !any_version.is_empty() || universal || pinned.is_empty();
    for (_, taking) in &mut pinned {
        taking.extend(any_version.iter().copied());
    }
    pinned.sort_by_cached_key(|(version, taking)| {
        (
            Reverse(
                taking
                    .iter()
                    .filter(|spec| preferred(spec, request))
                    .count(),
            ),
            Reverse(taking.len()),
            Reverse(version.code),
            Reverse(version.release_numbers()),
        )
    });
    let mut choices: Vec<VersionChoice> = pinned
        .into_iter()
        .map(|(version, taking)| choice(Some(version), &taking, request))
        .collect();
    if listed_any {
        choices.push(choice(None, &any_version, request));
    }
    choices
}

fn choice(
    version: Option<AppVersion>,
    taking: &[&PatchSpec],
    request: &VersionsRequest,
) -> VersionChoice {
    let mut bundles: Vec<String> = Vec::new();
    for spec in taking {
        if !bundles.contains(&spec.bundle) {
            bundles.push(spec.bundle.clone());
        }
    }
    bundles.sort_by_key(|bundle| !request.preferred_bundles.contains(bundle));
    VersionChoice {
        version,
        patches: taking.len() as u32,
        bundles,
    }
}

fn preferred(spec: &PatchSpec, request: &VersionsRequest) -> bool {
    request.preferred_bundles.contains(&spec.bundle)
}

fn same_version(a: &AppVersion, b: &AppVersion) -> bool {
    match (&a.name, &b.name) {
        (Some(a), Some(b)) => a == b,
        _ => a.code.is_some() && a.code == b.code,
    }
}
