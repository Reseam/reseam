// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};
use tracing::info;

use super::container::{self, Archive, MANIFEST_LIMIT, read_entry};
use super::manifest::BundleManifest;
use super::payload::{self, PayloadKind};
use super::store;
use super::{BundleInfo, PatchBundle};
use crate::error::{BundleError, Result};
use crate::patch::PatchSpec;

/// A bundle whose manifest signature and format version have been checked.
/// Payload hashes are checked when the payload is staged, by [`Self::stage`]
/// or by [`Self::load`].
pub struct BundleArchive {
    archive: Archive,
    manifest: BundleManifest,
    /// The SHA-256 of the signed manifest, which names every payload file's hash.
    manifest_hash: [u8; 32],
    public_key: [u8; 32],
    staged: Option<Result<Payload>>,
}

/// A bundle's payload, every file checked against the manifest.
struct Payload {
    directory: PathBuf,
    jars: Vec<PathBuf>,
    extension_dex: Vec<PathBuf>,
}

impl BundleArchive {
    pub fn open(path: &Path) -> Result<Self> {
        let mut archive = container::open(path)?;
        let manifest_bytes = read_entry(&mut archive, "manifest.toml", MANIFEST_LIMIT)?;
        let public_key: [u8; 32] = read_entry(&mut archive, "manifest.pubkey", 32)?
            .try_into()
            .map_err(|_| BundleError::Signature("manifest.pubkey must be 32 bytes"))?;
        let signature = Signature::from_slice(&read_entry(&mut archive, "manifest.sig", 64)?)
            .map_err(|_| BundleError::Signature("invalid Ed25519 signature"))?;
        VerifyingKey::from_bytes(&public_key)
            .map_err(|_| BundleError::Signature("invalid Ed25519 public key"))?
            .verify(&manifest_bytes, &signature)
            .map_err(|_| BundleError::Signature("verification failed"))?;
        Ok(Self {
            archive,
            manifest: BundleManifest::parse(&manifest_bytes)?,
            manifest_hash: Sha256::digest(&manifest_bytes).into(),
            public_key,
            staged: None,
        })
    }

    pub fn info(&self) -> &BundleInfo {
        &self.manifest.bundle
    }

    pub fn public_key(&self) -> &[u8; 32] {
        &self.public_key
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.manifest.files.keys().map(String::as_str)
    }

    /// Reads signed patch metadata without extracting payloads or executing code.
    /// Signature verification identifies the signer; it does not establish trust.
    pub fn patches(&self) -> &[PatchSpec] {
        &self.manifest.patches
    }

    /// The fingerprint of `patch`, one of [`Self::patches`], as hex. It changes
    /// only when the files of its module, or of a module that module uses, change.
    pub fn fingerprint(&self, patch: &PatchSpec) -> &str {
        self.manifest
            .fingerprints
            .get(&patch.id)
            .expect("opening checks that every catalog patch has a fingerprint")
    }

    /// Checks every payload file against the manifest, extracting the payload
    /// unless a previous run left it intact. It runs no code, so a host can
    /// stage a bundle while it opens the app; [`Self::load`] reports a failure.
    pub fn stage(&mut self) {
        if self.staged.is_none() {
            self.staged = Some(self.payload());
        }
    }

    fn payload(&mut self) -> Result<Payload> {
        let entries = payload::entries(&mut self.archive, &self.manifest.files)?;
        let directory = store::payload(&self.archive, &self.manifest_hash, &entries)?;
        let mut jars = Vec::new();
        let mut extension_dex = Vec::new();
        for entry in entries {
            let path = directory.join(entry.name);
            match entry.kind {
                PayloadKind::Jar => jars.push(path),
                PayloadKind::Dex => extension_dex.push(path),
                PayloadKind::Resource => {}
            }
        }
        jars.sort();
        extension_dex.sort();
        Ok(Payload {
            directory,
            jars,
            extension_dex,
        })
    }

    /// Stages the payload unless [`Self::stage`] did, and loads the code of
    /// the catalog patches whose ids are in `patches`. Only their declaring
    /// classes are initialized; the rest of the bundle runs no code.
    pub fn load(mut self, patches: &HashSet<String>) -> Result<PatchBundle> {
        info!(bundle = %self.manifest.bundle.name, "loading bundle");
        self.stage();
        let Payload {
            directory,
            jars,
            extension_dex,
        } = self.staged.take().expect("the payload was staged above")?;

        #[cfg(feature = "bridge")]
        let loaded = {
            let mut declarations = super::declarations::declarations(&jars)?;
            for members in declarations.values_mut() {
                members.retain(|declaration| patches.contains(&declaration.id));
            }
            declarations.retain(|_, members| !members.is_empty());
            crate::bridge::load_patches(&jars, &declarations, directory, &self.manifest.bundle)?
        };
        #[cfg(not(feature = "bridge"))]
        let loaded = Vec::new();

        let mut loaded_specs: Vec<_> = loaded.iter().map(crate::patch::Patch::spec).collect();
        let mut declared: Vec<_> = self
            .manifest
            .patches
            .iter()
            .filter(|spec| patches.contains(&spec.reference().id))
            .collect();
        loaded_specs.sort_by(|a, b| (&a.bundle, &a.id).cmp(&(&b.bundle, &b.id)));
        declared.sort_by(|a, b| (&a.bundle, &a.id).cmp(&(&b.bundle, &b.id)));
        if loaded_specs != declared {
            return Err(BundleError::CatalogMismatch.into());
        }

        info!(
            bundle = %self.manifest.bundle.name,
            patch_count = loaded.len(),
            extension_dex_count = extension_dex.len(),
            "bundle loaded"
        );
        Ok(PatchBundle {
            info: self.manifest.bundle,
            public_key: self.public_key,
            catalog: self.manifest.patches,
            patches: loaded,
            extension_dex,
        })
    }
}
