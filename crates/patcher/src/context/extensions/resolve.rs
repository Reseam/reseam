// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use reseam_dex::DexFile;

use super::{Definition, ExtensionSet};
use crate::error::Result;

impl ExtensionSet {
    /// The extension that defines `descriptor` for `bundle`: the bundle's own
    /// definition, else the first one loaded, from an extension the app links
    /// if one does.
    pub(super) fn provider(&self, descriptor: &str, bundle: &str) -> Option<usize> {
        let definitions = self.definitions.get(descriptor)?;
        let (definition, preferred) = definitions
            .iter()
            .find_map(|definition| Some((definition, definition.file_of(&self.files, bundle)?)))
            .unwrap_or((&definitions[0], definitions[0].files[0]));
        Some(self.linked_file(definition).unwrap_or(preferred))
    }

    fn linked_file(&self, definition: &Definition) -> Option<usize> {
        definition
            .files
            .iter()
            .copied()
            .find(|&file| self.files[file].file.is_none())
    }

    /// Whether the app links extension `index`'s definition of `descriptor`.
    /// Fails when it links another one.
    pub(super) fn links_same(&self, index: usize, descriptor: &str) -> Result<bool> {
        let Some((definition, linked)) = self
            .definitions
            .get(descriptor)
            .into_iter()
            .flatten()
            .find_map(|definition| Some((definition, self.linked_file(definition)?)))
        else {
            return Ok(false);
        };
        if !definition.files.contains(&index) {
            return Err(self.conflict(&self.files[index].source, descriptor.to_owned(), linked));
        }
        Ok(true)
    }

    /// Takes extension `index` to link into the app, without the classes the app
    /// already links, unless it is linked already.
    pub(super) fn take(&mut self, index: usize) -> Result<Option<DexFile>> {
        let Some(dex) = &self.files[index].file else {
            return Ok(None);
        };
        let mut linked = Vec::new();
        for header in dex.classes().headers() {
            if self.links_same(index, &dex.type_descriptor(header.class_type))? {
                linked.push(header.class_type);
            }
        }
        if linked.is_empty() {
            return Ok(self.files[index].file.take());
        }
        // Bundles built apart each ship their own copy of shared classes, such as the
        // java.lang.Record d8 synthesizes; one copy serves every extension that uses it.
        let mut trimmed = dex.clone();
        for class_type in linked {
            trimmed
                .remove_class(class_type)
                .map_err(|error| self.files[index].source.failed(error.into()))?;
        }
        let extension = &mut self.files[index];
        extension.untrimmed = extension.file.take();
        Ok(Some(trimmed))
    }

    /// The definition of `descriptor` for `bundle` in an extension not linked yet.
    pub(in crate::context) fn unlinked_class(
        &self,
        descriptor: &str,
        bundle: &str,
    ) -> Option<(&DexFile, usize)> {
        let dex = self.files[self.provider(descriptor, bundle)?]
            .file
            .as_ref()?;
        Some((dex, dex.find_class_index(descriptor)?))
    }
}
