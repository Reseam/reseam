// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reseam_apk::Extraction;
use reseam_model::{Abi, PatchPhase, PatchPhaseMetrics};

use crate::apk::OpenedApk;
use crate::bundles::OpenedBundle;
use crate::error::Result;
use crate::metrics::measure;
use crate::trust::TrustStore;

/// The APK and bundles of one request, each opened once.
pub(crate) struct Inputs {
    pub(crate) apk: Option<OpenedApk>,
    /// Opening the APK, the first phase of a run that patches it.
    pub(crate) opening: PatchPhaseMetrics,
    /// How long the APK and the bundles took to open together.
    pub(crate) elapsed: Duration,
    pub(crate) bundles: Vec<OpenedBundle>,
}

impl Inputs {
    /// Opens the APK as a device whose ABIs are `device_abis` installs it, all
    /// of it when empty, while the bundles open beside it. Fails when the APK
    /// cannot be opened; a bundle that cannot is kept with its error. A run
    /// gives the keys it trusts as `staging`, and the payloads of the bundles
    /// they sign are checked and extracted too.
    pub(crate) fn open(
        apk_path: Option<&str>,
        split_paths: &[String],
        device_abis: &[Abi],
        bundle_paths: &[String],
        staging: Option<&TrustStore>,
    ) -> Result<Self> {
        let started_at = Instant::now();
        let splits: Vec<PathBuf> = split_paths.iter().map(PathBuf::from).collect();
        let mut opened = None;
        let bundles = rayon::in_place_scope(|scope| {
            scope.spawn(|_| {
                opened = Some(measure(PatchPhase::OpenApk, || {
                    apk_path
                        .map(|path| {
                            OpenedApk::open(
                                Path::new(path),
                                &splits,
                                device_abis,
                                Extraction::Compressed,
                            )
                        })
                        .transpose()
                }));
            });
            bundle_paths
                .iter()
                .map(|path| {
                    let mut bundle = OpenedBundle::open(PathBuf::from(path));
                    if let Some(trust) = staging {
                        bundle.stage(trust);
                    }
                    bundle
                })
                .collect()
        });
        let (apk, opening) = opened.expect("the scope ran the task that opens the APK")?;
        Ok(Self {
            apk,
            opening,
            elapsed: started_at.elapsed(),
            bundles,
        })
    }
}
