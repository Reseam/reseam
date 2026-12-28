// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the selection starts the settings of the running patch's bundle from.

use boltffi::export;

use crate::bridge::phase::with_patch;
use crate::patch::ProfileSpec;

/// The key of the profile of its own that the settings host whose phase is
/// running starts from.
#[export]
pub fn running_profile() -> Option<String> {
    with_patch(|scope| {
        scope
            .profile
            .clone()
            .filter(|key| key != ProfileSpec::EVERYTHING_ON)
    })
}

/// Whether the engine's own profile was picked: every toggle starts switched on.
#[export]
pub fn starts_everything_on() -> bool {
    with_patch(|scope| scope.profile.as_deref() == Some(ProfileSpec::EVERYTHING_ON))
}
