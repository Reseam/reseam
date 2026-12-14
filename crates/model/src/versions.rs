// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::PatchMetadata;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[boltffi::data]
pub struct AppVersion {
    #[serde(default)]
    #[boltffi::default(None)]
    pub name: Option<String>,
    #[serde(default)]
    #[boltffi::default(None)]
    pub code: Option<i32>,
}

impl AppVersion {
    /// By code when both have one, since names need not grow with releases.
    pub fn release_order(&self, other: &Self) -> Option<Ordering> {
        if let (Some(code), Some(other_code)) = (self.code, other.code) {
            return Some(code.cmp(&other_code));
        }
        Some(self.release_numbers()?.cmp(&other.release_numbers()?))
    }

    pub fn release_numbers(&self) -> Option<Vec<u64>> {
        let name = self.name.as_deref()?.trim_start();
        let end = name
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(name.len());
        name[..end]
            .split('.')
            .map(|part| part.parse().ok())
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[boltffi::data]
pub struct VersionsRequest {
    pub patches: Vec<PatchMetadata>,
    pub package: String,
    /// Versions more of their patches take rank first.
    #[serde(default)]
    pub preferred_bundles: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[boltffi::data]
pub struct VersionChoice {
    /// None stands for any version.
    #[boltffi::default(None)]
    pub version: Option<AppVersion>,
    /// Patches for any version included.
    pub patches: u32,
    /// Preferred bundles first.
    pub bundles: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_order_prefers_codes_and_reads_named_releases() {
        let version = |name: Option<&str>, code| AppVersion {
            name: name.map(str::to_owned),
            code,
        };
        let stable = version(Some("357.17 - Stable"), Some(357_017));
        let alpha = version(Some("357.0 - Alpha"), Some(357_200));
        for (a, b, order) in [
            (&stable, &alpha, Some(Ordering::Less)),
            (
                &version(Some("357.17 - Stable"), None),
                &alpha,
                Some(Ordering::Greater),
            ),
            (
                &version(Some("21.40.166"), None),
                &version(Some("21.40.9"), None),
                Some(Ordering::Greater),
            ),
            (
                &version(Some("beta"), None),
                &version(Some("1.0"), None),
                None,
            ),
            (&version(None, None), &stable, None),
        ] {
            assert_eq!(a.release_order(b), order, "{a:?} against {b:?}");
        }
    }
}
