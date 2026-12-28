// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::PatchSelection;
use crate::error::{PatcherError, Result};
use crate::patch::{PatchSpec, ProfileSpec};

/// The profile `selection` picks for each patch of `specs`, by position. A
/// settings host that offers a bundle's profile an app of `package` takes it.
/// Every patch of a bundle takes the engine's own, since a signed catalog does
/// not say which one is the host. A profile no patch takes fails.
pub(super) fn chosen(
    specs: &[&PatchSpec],
    selection: &PatchSelection,
    package: Option<&str>,
) -> Result<Vec<Option<String>>> {
    let mut chosen = vec![None; specs.len()];
    for (bundle, key) in selection.profiles.iter().flatten() {
        let mut takers = specs
            .iter()
            .zip(&mut chosen)
            .filter(|(spec, _)| {
                spec.bundle == *bundle
                    && (key == ProfileSpec::EVERYTHING_ON
                        || spec.profiles.iter().any(|profile| profile.key == *key)
                            && spec
                                .compatibility
                                .package_incompatibility(package)
                                .is_none())
            })
            .peekable();
        if takers.peek().is_none() {
            return Err(PatcherError::InvalidSelection(format!(
                "bundle '{bundle}' offers no profile '{key}' for this app"
            )));
        }
        for (_, profile) in takers {
            *profile = Some(key.clone());
        }
    }
    Ok(chosen)
}
