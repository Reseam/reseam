// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Extracted bundle payloads, kept between runs: one directory per signed
//! manifest, named by its SHA-256. A runtime keeps what it derives from loaded
//! code beside the code, so a payload that stays in place is verified and
//! compiled once instead of on every run.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use flate2::CrcReader;
use rayon::prelude::*;
use reseam_storage::{cache_root, copy_hashed};

use super::container::Archive;
use super::payload::{self, Entry};
use crate::error::Result;

/// Written into a payload's directory each time it is used.
const STAMP: &str = ".used";

/// How long a payload stays after its last use.
const KEPT: Duration = Duration::from_hours(7 * 24);

/// Where the payload of the bundle whose manifest hashes to `manifest` is kept.
pub(super) fn directory(manifest: &[u8; 32]) -> PathBuf {
    cache_root().join("bundles").join(hex::encode(manifest))
}

/// The directory holding `entries` of the bundle whose manifest hashes to
/// `manifest`, every file equal to its declared hash: the one a previous run
/// left when it still is, otherwise extracted from `archive` now.
pub(super) fn payload(
    archive: &Archive,
    manifest: &[u8; 32],
    entries: &[Entry],
) -> Result<PathBuf> {
    let directory = directory(manifest);
    let store = directory.parent().expect("payloads are in the store");
    fs::create_dir_all(store)?;
    if !intact(&directory, entries) {
        install(
            &extract(archive, entries, store)?,
            store,
            &directory,
            entries,
        )?;
        sweep(store, &directory);
    }
    File::create(directory.join(STAMP))?;
    Ok(directory)
}

/// Whether `directory` holds every entry with its declared content, which is
/// also what the archive records: an archive that carries something else is
/// extracted, and fails on the entry that differs from the manifest.
fn intact(directory: &Path, entries: &[Entry]) -> bool {
    entries.par_iter().all(|entry| {
        File::open(directory.join(&entry.name))
            .and_then(|file| {
                let mut file = CrcReader::new(file);
                Ok((copy_hashed(&mut file, &mut io::sink())?, file.crc().sum()))
            })
            .is_ok_and(|digests| digests == (entry.hash, entry.crc32))
    })
}

/// Extracts `entries` into a new directory of `store`.
fn extract(archive: &Archive, entries: &[Entry], store: &Path) -> Result<tempfile::TempDir> {
    let fresh = tempfile::Builder::new().prefix(".new-").tempdir_in(store)?;
    payload::copy(archive, entries, |entry| {
        let path = fresh.path().join(&entry.name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        Ok(File::create(path)?)
    })?;
    // ART refuses to load writable code on Android 14 and later.
    #[cfg(target_os = "android")]
    for entry in entries {
        if entry.kind != payload::PayloadKind::Resource {
            let path = fresh.path().join(&entry.name);
            let mut permissions = fs::metadata(&path)?.permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&path, permissions)?;
        }
    }
    Ok(fresh)
}

/// Moves `fresh` to `directory`, in place of a damaged payload there. Another
/// run can install the same payload first; its directory is used when intact.
fn install(
    fresh: &tempfile::TempDir,
    store: &Path,
    directory: &Path,
    entries: &[Entry],
) -> Result<()> {
    if directory.exists() {
        let damaged = tempfile::Builder::new().prefix(".old-").tempdir_in(store)?;
        fs::rename(directory, damaged.path().join("payload"))?;
    }
    match fs::rename(fresh.path(), directory) {
        Ok(()) => Ok(()),
        Err(_) if intact(directory, entries) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Removes the payloads of `store` unused for [`KEPT`], and what interrupted
/// runs left behind. Cleanup is best effort: a payload that stays costs space only.
fn sweep(store: &Path, current: &Path) {
    // A WASI host's filesystem keeps no timestamps, so every payload there
    // would look unused. The host removes its files when its worker ends.
    if cfg!(target_os = "wasi") {
        return;
    }
    let Ok(entries) = fs::read_dir(store) else {
        return;
    };
    let now = SystemTime::now();
    let others = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != current);
    for path in others {
        let used = fs::metadata(path.join(STAMP))
            .or_else(|_| fs::metadata(&path))
            .and_then(|metadata| metadata.modified());
        if used.is_ok_and(|used| now.duration_since(used).is_ok_and(|age| age > KEPT)) {
            drop(fs::remove_dir_all(path));
        }
    }
}
