// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use rayon::prelude::*;
use reseam_dex::{DexFile, Loading, ParseOptions, parse_file, write_class};

use super::{Definition, ExtensionDex, ExtensionSet, Source};
use crate::error::{ExtensionError, PatcherError, Result};

fn options() -> ParseOptions {
    ParseOptions {
        classes: Loading::Deferred,
        ..ParseOptions::default()
    }
}

impl Source {
    /// The DEX parsed from this source, once every class of it decodes.
    fn checked(&self, parsed: reseam_dex::Result<DexFile>) -> Result<DexFile> {
        let dex = parsed.map_err(|error| self.failed(error.into()))?;
        let mut validation = dex.classes().clone();
        for index in (0..validation.len()).rev() {
            drop(
                validation
                    .remove(index, options())
                    .map_err(|source| self.failed(ExtensionError::Class { index, source }))?,
            );
        }
        Ok(dex)
    }
}

impl ExtensionSet {
    /// The app runtime the engine embeds, which every patch run can link.
    pub fn app_runtime() -> Self {
        #[cfg_attr(
            not(feature = "bridge"),
            expect(unused_mut, reason = "only the Kotlin bridge links the app runtime")
        )]
        let mut set = Self {
            files: Vec::new(),
            definitions: HashMap::new(),
            warned: HashSet::new(),
        };
        #[cfg(feature = "bridge")]
        Source::AppRuntime
            .checked(reseam_dex::parse(crate::app_runtime::DEX, options()))
            .and_then(|dex| set.add(Source::AppRuntime, dex))
            .expect("the build embeds the app runtime as valid DEX");
        set
    }

    /// The app runtime, then each named bundle's extension files, which are read
    /// and checked together and added in order. Bundles may define a class
    /// differently; only linking both definitions into one app fails.
    pub fn load(bundles: &[(&str, &[PathBuf])]) -> Result<Self> {
        let mut set = Self::app_runtime();
        let files: Vec<(Source, DexFile)> = bundles
            .par_iter()
            .flat_map(|&(bundle, paths)| {
                let bundle = Arc::<str>::from(bundle);
                paths.par_iter().map(move |path| {
                    let source = Source::Bundle {
                        bundle: Arc::clone(&bundle),
                        path: path.clone(),
                    };
                    // SAFETY: extension bundles live in a private scratch directory and stay immutable while mapped.
                    let dex = source.checked(unsafe { parse_file(path, options()) })?;
                    Ok((source, dex))
                })
            })
            .collect::<Result<_>>()?;
        for (source, dex) in files {
            set.add(source, dex)?;
        }
        Ok(set)
    }

    fn add(&mut self, source: Source, dex: DexFile) -> Result<()> {
        let failed = |reason| source.failed(reason);
        let index = self.files.len();
        let bundle = source.bundle();
        for (class_idx, header) in dex.classes().headers().enumerate() {
            let descriptor = dex.type_descriptor(header.class_type).into_owned();
            if bundle.is_some() && descriptor.starts_with(crate::app_runtime::PACKAGE) {
                return Err(failed(ExtensionError::RuntimeClass(descriptor)));
            }
            let mut same = None;
            for (position, definition) in self
                .definitions
                .get(&descriptor)
                .into_iter()
                .flatten()
                .enumerate()
            {
                if self.defines_same(definition.files[0], &descriptor, &dex, class_idx, &source)? {
                    same = Some(position);
                } else if let Some(own) =
                    bundle.and_then(|bundle| definition.file_of(&self.files, bundle))
                {
                    return Err(self.conflict(&source, descriptor, own));
                }
            }
            let definitions = self.definitions.entry(descriptor).or_default();
            match same {
                Some(position) => definitions[position].files.push(index),
                None => definitions.push(Definition { files: vec![index] }),
            }
        }
        self.files.push(ExtensionDex {
            source,
            file: Some(dex),
            untrimmed: None,
        });
        Ok(())
    }

    /// Whether extension `other` defines `descriptor` exactly as class `class_idx` of `dex`.
    fn defines_same(
        &self,
        other: usize,
        descriptor: &str,
        dex: &DexFile,
        class_idx: usize,
        source: &Source,
    ) -> Result<bool> {
        let provider = &self.files[other];
        let provider_dex = provider
            .file
            .as_ref()
            .expect("extensions are linked only after every bundle is loaded");
        let provider_idx = provider_dex
            .find_class_index(descriptor)
            .expect("a definition's extensions define its class");
        let image = |dex: &DexFile, class_idx: usize, source: &Source| {
            write_class(dex, class_idx).map_err(|error| PatcherError::Extension {
                file: source.to_string(),
                reason: error.into(),
            })
        };
        Ok(image(provider_dex, provider_idx, &provider.source)? == image(dex, class_idx, source)?)
    }
}
