// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use tracing::debug;

use super::{class_of, is_platform};
use crate::context::{ClassLocation, PatchContext, undo};
use crate::error::Result;

impl PatchContext<'_> {
    /// Makes sure every class the descriptors refer to is defined, merging
    /// extension DEX files as needed. A reference nothing defines is logged
    /// once, since it is almost always a typo in the patch.
    pub fn link_types<'s>(&mut self, descriptors: impl IntoIterator<Item = &'s str>) -> Result<()> {
        for descriptor in descriptors {
            let Some(class) = class_of(descriptor) else {
                continue;
            };
            if is_platform(class) || self.link_class(class)? {
                continue;
            }
            if self.extensions.warned.insert(class.to_owned()) {
                self.journal
                    .record(undo::Part::Warned(class.to_owned()), || {
                        undo::Undo::Warned(class.to_owned())
                    });
                self.log().warn(format!(
                    "{class} is not defined by the app or any extension in the bundle"
                ));
            }
        }
        Ok(())
    }

    pub fn find_or_link_class(&mut self, descriptor: &str) -> Result<Option<ClassLocation>> {
        self.link_class(descriptor)?;
        Ok(self.find_class(descriptor))
    }

    /// The bundle of the running patch, whose own extensions define classes for it.
    pub(in crate::context) fn bundle(&self) -> &str {
        &self.scope.log.patch().bundle
    }

    /// Whether the app or an extension defines `class`. Links the extension the
    /// running patch's bundle resolves it to, unless the app already has it.
    fn link_class(&mut self, class: &str) -> Result<bool> {
        let Some(index) = self.extensions.provider(class, self.bundle()) else {
            return Ok(self.find_class(class).is_some());
        };
        if self.find_class(class).is_some() {
            self.extensions.links_same(index, class)?;
        } else {
            self.merge_extension(index)?;
        }
        Ok(true)
    }

    /// Links extension `index` and the extensions that define the classes it
    /// refers to, as the running patch's bundle resolves them.
    fn merge_extension(&mut self, index: usize) -> Result<()> {
        let bundle = self.bundle().to_owned();
        let mut pending = vec![index];
        while let Some(index) = pending.pop() {
            let Some(dex) = self.extensions.take(index)? else {
                continue;
            };
            debug!(source = %self.extensions.files[index].source, "linking extension");
            pending.extend(
                dex.types()
                    .iter()
                    .filter_map(|string| {
                        self.extensions
                            .provider(dex.strings().get(string).as_ref(), &bundle)
                    })
                    .filter(|&provider| provider != index),
            );
            let dex_index = self.apk.dex().len();
            self.journal
                .record(undo::Part::Merge(index), || undo::Undo::Merged {
                    extension: index,
                    dex: dex_index,
                });
            self.apk_mut().add_dex(dex);
        }
        Ok(())
    }
}
