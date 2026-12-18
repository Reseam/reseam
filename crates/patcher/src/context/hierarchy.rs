// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashSet;

use reseam_dex::DexFile;

use super::PatchContext;
use super::extensions::is_platform;

const OBJECT: &str = "Ljava/lang/Object;";

fn is_integral(descriptor: &str) -> bool {
    matches!(descriptor, "Z" | "B" | "S" | "C" | "I")
}

fn is_reference(descriptor: &str) -> bool {
    descriptor.starts_with(['L', '['])
}

/// The classes a walk up an ancestry reached but could not read, ordered by what they leave open.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Unread {
    Nothing,
    /// Only classes the device provides, which never extend app or extension classes.
    Platform,
    /// A class neither the device nor the app and its extensions provide, which could extend anything.
    Unknown,
}

/// What a walk up a class's ancestry found.
struct Ancestry {
    /// The classes and interfaces reached, including ones the walk could not read further.
    known: HashSet<String>,
    unread: Unread,
}

impl PatchContext<'_> {
    /// Whether a value of type `actual` may be stored where `expected` is declared. A class
    /// whose ancestry leaves the app and its extensions cannot be proven unrelated, so it passes.
    pub fn is_assignable(&self, actual: &str, expected: &str) -> bool {
        if actual == expected || is_integral(actual) && is_integral(expected) {
            return true;
        }
        if !is_reference(actual) || !is_reference(expected) {
            return false;
        }
        if expected == OBJECT {
            return true;
        }
        if let Some(element) = actual.strip_prefix('[') {
            return match expected.strip_prefix('[') {
                Some(destination) if is_reference(element) => {
                    self.is_assignable(element, destination)
                }
                Some(destination) => element == destination,
                None => matches!(expected, "Ljava/lang/Cloneable;" | "Ljava/io/Serializable;"),
            };
        }
        if expected.starts_with('[') {
            return false;
        }
        let ancestry = self.ancestry(actual);
        ancestry.unread != Unread::Nothing
            || ancestry.known.contains(expected)
            || self.ancestry(expected).unread != Unread::Nothing
    }

    /// Whether `class` is `ancestor` or extends or implements it, as the runtime decides who may
    /// reach a protected member. Platform classes never extend app or extension classes, so the
    /// answer stays open only for an `ancestor` the app and its extensions don't define, or a
    /// `class` whose ancestry reaches a class neither the platform nor they provide.
    pub fn is_subclass(&self, class: &str, ancestor: &str) -> bool {
        let ancestry = self.ancestry(class);
        ancestry.known.contains(ancestor)
            || ancestry.unread == Unread::Unknown
            || self.class_definition(ancestor).is_none()
    }

    /// `class` and every class and interface it extends or implements, as far as the app and its
    /// extensions define them.
    fn ancestry(&self, class: &str) -> Ancestry {
        let mut ancestry = Ancestry {
            known: HashSet::new(),
            unread: Unread::Nothing,
        };
        let mut pending = vec![class.to_owned()];
        while let Some(class) = pending.pop() {
            if !ancestry.known.insert(class.clone()) || class == OBJECT {
                continue;
            }
            let Some((dex, index)) = self.class_definition(&class) else {
                let unread = if is_platform(&class) {
                    Unread::Platform
                } else {
                    Unread::Unknown
                };
                ancestry.unread = ancestry.unread.max(unread);
                continue;
            };
            let descriptor = |ty| dex.type_descriptor(ty).into_owned();
            pending.extend(dex.classes().header(index).superclass.map(descriptor));
            pending.extend(dex.classes().interfaces(index).into_iter().map(descriptor));
        }
        ancestry
    }

    fn class_definition(&self, descriptor: &str) -> Option<(&DexFile, usize)> {
        match self.find_class(descriptor) {
            Some(location) => Some((self.dex_file(location.dex_idx)?, location.class_idx)),
            None => self.extensions.unlinked_class(descriptor, self.bundle()),
        }
    }
}
