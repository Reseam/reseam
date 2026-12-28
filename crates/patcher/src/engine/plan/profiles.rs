// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::PatchSelection;
use crate::error::{PatcherError, Result};
use crate::patch::PatchSpec;

/// The profile `selection` picks for each settings host of `specs`, by
/// position: every host of a bundle that offers its profile an app of `package`
/// takes it. A profile none offers fails.
pub(super) fn chosen(
    specs: &[&PatchSpec],
    selection: &PatchSelection,
    package: Option<&str>,
) -> Result<Vec<Option<String>>> {
    let mut chosen = vec![None; specs.len()];
    for (bundle, key) in selection.profiles.iter().flatten() {
        let mut hosts = specs
            .iter()
            .zip(&mut chosen)
            .filter(|(spec, _)| {
                spec.bundle == *bundle
                    && spec.profiles.iter().any(|profile| profile.key == *key)
                    && spec
                        .compatibility
                        .package_incompatibility(package)
                        .is_none()
            })
            .peekable();
        if hosts.peek().is_none() {
            return Err(PatcherError::InvalidSelection(format!(
                "bundle '{bundle}' offers no profile '{key}' for this app"
            )));
        }
        for (_, profile) in hosts {
            *profile = Some(key.clone());
        }
    }
    Ok(chosen)
}
