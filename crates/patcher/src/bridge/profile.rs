// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use boltffi::export;

use crate::bridge::phase::with_patch;

/// The key of the profile the selection picked for the settings host whose
/// phase is running.
#[export]
pub fn running_profile() -> Option<String> {
    with_patch(|scope| scope.profile.clone())
}
