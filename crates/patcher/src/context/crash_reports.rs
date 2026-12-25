// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Crash reporting, which the engine adds to every installed build whatever patches run: the app
//! runtime's `CrashReports` hands the app's crashes to Reseam Manager. Manager reads a mounted
//! build's crashes itself, as root.

use super::PatchContext;
use crate::error::{PatcherError, Result};

const REPORTER: &str = "Lapp/reseam/runtime/CrashReports;";
const REPORTER_NAME: &str = "app.reseam.runtime.CrashReports";
const MANAGER_AUTHORITY: &str = "app.reseam.manager.crashes";

impl PatchContext<'_> {
    /// Declares the reporter as the provider Android creates first in the app's main process, and
    /// lets the app see Reseam Manager's. An app without `<application>` has no components, so
    /// none of its code runs to crash.
    pub(crate) fn declare_crash_reports(&mut self) -> Result<()> {
        if self
            .apk()
            .base()
            .manifest()
            .find_element("application")
            .is_none()
        {
            return Ok(());
        }
        self.link_crash_reports()?;
        let manifest = self.apk_mut().base_mut().manifest_mut();
        let package = manifest
            .package_name()
            .ok_or(PatcherError::CrashReportsManifest("manifest package"))?
            .into_owned();
        if !manifest.add_provider(
            REPORTER_NAME,
            &format!("{package}.reseam.crashes"),
            i32::MAX,
        ) {
            return Err(PatcherError::CrashReportsManifest("application"));
        }
        if !manifest.add_provider_query(MANAGER_AUTHORITY) {
            return Err(PatcherError::CrashReportsManifest("manifest"));
        }
        Ok(())
    }

    fn link_crash_reports(&mut self) -> Result<()> {
        self.find_or_link_class(REPORTER)?
            .expect("the build embeds the app runtime, which defines CrashReports");
        Ok(())
    }
}
