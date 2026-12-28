// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use rayon::prelude::*;
use reseam_storage::copy_hashed;

use super::CONTROL_ENTRIES;
use super::container::Archive;
use crate::error::{BundleError, Result};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PayloadKind {
    Jar,
    Dex,
    Resource,
}

/// Windows device names, reserved in every directory with any extension.
const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// What the payload entry `name` holds: patch jars and extension DEX at the
/// root, anything under `resources/`.
pub(super) fn payload_kind(name: &str) -> Result<PayloadKind> {
    if !name.split('/').all(is_portable) {
        return Err(BundleError::UnsafePath(name.to_owned()).into());
    }
    let extension = Path::new(name).extension();
    if name.starts_with("resources/") {
        Ok(PayloadKind::Resource)
    } else if !name.contains('/') && extension.is_some_and(|extension| extension == "jar") {
        Ok(PayloadKind::Jar)
    } else if !name.contains('/') && extension.is_some_and(|extension| extension == "dex") {
        Ok(PayloadKind::Dex)
    } else {
        Err(BundleError::UnsupportedPayload(name.to_owned()).into())
    }
}

/// Whether a path part means the same file on every host. Windows interprets
/// backslashes, drive prefixes and device names even in archives made on Unix.
fn is_portable(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
    !(part.is_empty()
        || part == "."
        || part == ".."
        || part.contains(['\\', ':', '\0'])
        || part.ends_with(['.', ' '])
        || part.chars().any(char::is_control)
        || RESERVED_NAMES.contains(&stem.as_str()))
}

/// A payload file of an archive, as its manifest declares it.
pub(super) struct Entry {
    index: usize,
    pub(super) name: String,
    pub(super) kind: PayloadKind,
    pub(super) hash: [u8; 32],
    /// The CRC-32 the archive records for the entry.
    pub(super) crc32: u32,
}

/// The payload entries of `archive`, in archive order, with the SHA-256
/// `declared`, the manifest, gives each by name. An entry the manifest does
/// not declare and a declared file the archive lacks both fail.
pub(super) fn entries(
    archive: &mut Archive,
    declared: &BTreeMap<String, String>,
) -> Result<Vec<Entry>> {
    let mut remaining: BTreeSet<&str> = declared.keys().map(String::as_str).collect();
    let mut entries = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index)?;
        let (name, crc32) = (entry.name().to_string(), entry.crc32());
        if entry.is_dir() || CONTROL_ENTRIES.contains(&name.as_str()) {
            continue;
        }
        if !remaining.remove(name.as_str()) {
            return Err(BundleError::UndeclaredPayload(name).into());
        }
        let hash: [u8; 32] = hex::decode(&declared[&name])
            .ok()
            .and_then(|hash| hash.try_into().ok())
            .ok_or_else(|| BundleError::PayloadHash(name.clone()))?;
        let kind = payload_kind(&name)?;
        entries.push(Entry {
            index,
            name,
            kind,
            hash,
            crc32,
        });
    }
    if !remaining.is_empty() {
        return Err(BundleError::MissingPayload.into());
    }
    Ok(entries)
}

/// Copies each of `entries` from `archive` to the writer `open` gives for it.
/// An entry that differs from its declared hash fails.
pub(super) fn copy<W: Write + Send>(
    archive: &Archive,
    entries: &[Entry],
    open: impl Fn(&Entry) -> Result<W> + Sync,
) -> Result<()> {
    entries
        .par_iter()
        .try_for_each_with(archive.clone(), |archive, entry| {
            let mut data = archive.by_index(entry.index)?;
            let hash = copy_hashed(&mut data, &mut open(entry)?).map_err(|source| {
                BundleError::Payload {
                    name: entry.name.clone(),
                    source,
                }
            })?;
            if hash != entry.hash {
                return Err(BundleError::HashMismatch(entry.name.clone()).into());
            }
            Ok(())
        })
}
