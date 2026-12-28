// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

mod component;
mod dex;
mod dex_set;
mod open;
pub(crate) use open::order_components;
mod entries;
mod entry_reader;
mod fold;
mod native;
mod presentation;
mod resources;
mod undo;
mod write;

use std::borrow::Cow;
use std::collections::HashSet;

use reseam_model::Abi;

pub use component::ApkComponent;
pub use dex_set::DexSet;
pub use entry_reader::EntryReader;
pub use native::NativeLibrary;
pub use presentation::{ApplicationIcon, IconLayer};
pub use write::{ApkWriteOptions, SignaturePolicy};

/// Owns a base APK and its splits, parsed documents and staged entry changes.
/// Input files must remain unchanged while this file-backed session lives.
/// Component and DEX indices stay stable; deleted DEX entries leave empty slots.
pub struct ApkFile {
    options: reseam_dex::ParseOptions,
    components: Vec<ApkComponent>,
    dex: DexSet,
    /// Where the components of a container were extracted, removed with the session.
    scratch: Option<reseam_storage::ScratchDir>,
    /// Whether a patch asked for [`Self::fold_dex`] before the APK is written.
    folds_dex: bool,
    /// The ABIs of the device the set is for, most preferred first; empty when it is for any.
    device: Vec<Abi>,
    journal: reseam_journal::Journal<undo::Part, undo::Undo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct ComponentIndex(usize);

impl ApkFile {
    /// Ends the session. On Unix it does not wait for the files to close:
    /// closing the last handle of a deleted file waits while the filesystem
    /// lets go of what was written to it, which for the APKs of a container
    /// outlasts signing. The scratch directory is removed first, so a process
    /// that ends meanwhile leaves nothing behind. Elsewhere an open file
    /// cannot be deleted, so the files close first.
    pub fn close(mut self) {
        if cfg!(unix) {
            drop(self.scratch.take());
            rayon::spawn(move || drop(self));
        }
    }

    pub fn components(&self) -> &[ApkComponent] {
        &self.components
    }

    pub fn component(&self, index: usize) -> Option<&ApkComponent> {
        self.components.get(index)
    }

    pub fn component_mut(&mut self, index: usize) -> Option<&mut ApkComponent> {
        self.components.get_mut(index)
    }

    pub fn component_by_name(&self, name: &str) -> Option<usize> {
        self.components
            .iter()
            .position(|component| component.name() == name)
    }

    pub fn base(&self) -> &ApkComponent {
        &self.components[0]
    }

    pub fn base_mut(&mut self) -> &mut ApkComponent {
        &mut self.components[0]
    }

    /// The sum of every component's manifest revision.
    pub fn manifest_revision(&self) -> u64 {
        self.components
            .iter()
            .map(ApkComponent::manifest_revision)
            .sum()
    }

    pub fn package_name(&self) -> Option<Cow<'_, str>> {
        self.base().manifest().package_name()
    }

    pub fn version_code(&self) -> Option<i32> {
        self.base().manifest().version_code()
    }

    pub fn version_name(&self) -> Option<Cow<'_, str>> {
        self.base().manifest().version_name()
    }

    /// Every entry across all components, base first, without duplicates.
    pub fn entry_names(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        self.components
            .iter()
            .flat_map(ApkComponent::entry_names)
            .filter(|name| seen.insert(name.clone()))
            .collect()
    }
}
