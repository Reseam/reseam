// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use tracing::instrument;

use super::ApkWriteOptions;
use crate::apk_file::{ApkComponent, ApkFile};
use crate::error::{Result, invalid};

impl ApkFile {
    /// Writes complete component APKs under their input file names. Output is
    /// staged in temporary files before publication. Duplicate output names and
    /// paths pointing to the input are errors. Dirty state is retained, so the
    /// session can be written repeatedly.
    /// Edited v041 containers retain their physical entry and logical member
    /// order, including any pool-sized parts required by overflow.
    #[instrument(level = "info", skip_all)]
    pub fn write_to(
        &self,
        output_dir: impl AsRef<Path>,
        options: ApkWriteOptions,
    ) -> Result<Vec<PathBuf>> {
        let output_dir = output_dir.as_ref();
        std::fs::create_dir_all(output_dir)?;
        let paths: Vec<_> = self
            .outputs()?
            .into_iter()
            .map(|(_, file_name)| output_dir.join(file_name))
            .collect();
        for path in &paths {
            if path.exists() {
                let destination = reseam_storage::canonicalize(path)?;
                for component in &self.components {
                    if destination == reseam_storage::canonicalize(component.path())? {
                        return Err(invalid(
                            "apk output",
                            format!("{} is an input APK", path.display()),
                        ));
                    }
                }
            }
        }
        let staging = paths
            .iter()
            .map(|_| tempfile::NamedTempFile::new_in(output_dir))
            .collect::<io::Result<Vec<_>>>()?;
        self.write_files(
            options,
            staging
                .iter()
                .map(tempfile::NamedTempFile::reopen)
                .collect::<io::Result<_>>()?,
        )?;
        for (file, path) in staging.into_iter().zip(&paths) {
            file.persist(path).map_err(|error| error.error)?;
        }
        Ok(paths)
    }

    /// Each component with the file name it is written under, validated to be
    /// UTF-8 and distinct.
    pub fn outputs(&self) -> Result<Vec<(&ApkComponent, &str)>> {
        let mut used = HashSet::new();
        self.components
            .iter()
            .map(|component| {
                let file_name = component
                    .path()
                    .file_name()
                    .and_then(|name| name.to_str())
                    .ok_or_else(|| {
                        invalid(
                            "apk output",
                            format!("{} has no UTF-8 file name", component.path().display()),
                        )
                    })?;
                if !used.insert(file_name) {
                    return Err(invalid(
                        "apk output",
                        format!("duplicate output file name {file_name}"),
                    ));
                }
                Ok((component, file_name))
            })
            .collect()
    }
}
