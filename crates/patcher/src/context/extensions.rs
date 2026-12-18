// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

mod link;
mod load;
mod resolve;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use reseam_dex::DexFile;

use crate::error::{ExtensionError, PatcherError};

pub struct ExtensionSet {
    files: Vec<ExtensionDex>,
    /// The distinct definitions of each class, in load order.
    definitions: HashMap<String, Vec<Definition>>,
    warned: HashSet<String>,
}

struct ExtensionDex {
    source: Source,
    /// The DEX while it is not linked into the app.
    file: Option<DexFile>,
    /// The whole DEX while the app links it without classes it already had.
    untrimmed: Option<DexFile>,
}

/// The extensions that define a class the same way, in load order.
struct Definition {
    files: Vec<usize>,
}

impl Definition {
    fn file_of(&self, files: &[ExtensionDex], bundle: &str) -> Option<usize> {
        self.files
            .iter()
            .copied()
            .find(|&file| files[file].source.bundle() == Some(bundle))
    }
}

enum Source {
    AppRuntime,
    Bundle { bundle: Arc<str>, path: PathBuf },
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AppRuntime => f.write_str("the app runtime"),
            Self::Bundle { bundle, path } => {
                write!(
                    f,
                    "{bundle}/{}",
                    path.file_name().unwrap_or_default().display()
                )
            }
        }
    }
}

impl Source {
    fn bundle(&self) -> Option<&str> {
        match self {
            Self::AppRuntime => None,
            Self::Bundle { bundle, .. } => Some(bundle),
        }
    }

    fn failed(&self, reason: ExtensionError) -> PatcherError {
        PatcherError::Extension {
            file: self.to_string(),
            reason,
        }
    }
}

impl ExtensionSet {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    fn conflict(&self, source: &Source, descriptor: String, other: usize) -> PatcherError {
        source.failed(ExtensionError::Conflict {
            descriptor,
            other: self.files[other].source.to_string(),
        })
    }

    /// Takes back extension `index`, which a rollback removed from the app.
    pub(super) fn restore(&mut self, index: usize, dex: DexFile) {
        let extension = &mut self.files[index];
        extension.file = Some(extension.untrimmed.take().unwrap_or(dex));
    }

    pub(super) fn forget_warning(&mut self, class: &str) {
        self.warned.remove(class);
    }
}

fn class_of(descriptor: &str) -> Option<&str> {
    let element = descriptor.trim_start_matches('[');
    element.starts_with('L').then_some(element)
}

/// Whether the device provides the class, so no app or extension class is among its ancestors.
pub(super) fn is_platform(descriptor: &str) -> bool {
    const PLATFORM: [&str; 10] = [
        "Ljava/",
        "Ljavax/",
        "Landroid/",
        "Ldalvik/",
        "Llibcore/",
        "Lsun/",
        "Lorg/json/",
        "Lorg/xml/",
        "Lorg/w3c/",
        "Lorg/apache/http/",
    ];
    PLATFORM.iter().any(|prefix| descriptor.starts_with(prefix))
}
