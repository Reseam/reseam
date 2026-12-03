// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fmt::Display;
use std::num::NonZeroUsize;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use semver::Version;
use tracing::info;
use url::Url;

use super::directory::Directory;
use super::file_name;
use super::forge::Forge;
use reseam_model::ReleaseIndex;

use super::index;
use super::s3::S3;
use crate::app::{ReleaseArgs, Target};

/// Where a release's files go.
pub(super) enum Store {
    /// Assets of the forge release for the tag.
    Forge(Forge),
    Files(Files),
}

impl Store {
    pub fn open(args: &ReleaseArgs) -> Result<Self> {
        let storage: Box<dyn Storage> = match &args.to {
            Target::Forge => {
                ensure!(
                    args.public_url.is_none(),
                    "--public-url is for s3 and folder targets"
                );
                ensure!(
                    !args.forge_release,
                    "--forge-release is for s3 and folder targets"
                );
                ensure!(args.keep.is_none(), "--keep is for s3 and folder targets");
                return Ok(Self::Forge(Forge::from_env()?));
            }
            Target::S3 { bucket, prefix } => Box::new(S3::from_env(bucket, prefix)?),
            Target::Directory(root) => Box::new(Directory::new(root.clone())),
        };
        Ok(Self::Files(Files {
            storage,
            public_url: args.public_url.clone(),
        }))
    }

    pub fn previous_index(&self, name: &str) -> Result<Option<ReleaseIndex>> {
        let json = match self {
            Self::Forge(forge) => forge.latest_asset(name)?,
            Self::Files(files) => files.storage.get(name)?,
        };
        json.as_deref().map(index::parse).transpose()
    }

    pub fn download_url(&self, tag: &str, name: &str) -> Result<Url> {
        match self {
            Self::Forge(forge) => Ok(forge.asset_url(tag, name)),
            Self::Files(files) => files.download_url(tag, name),
        }
    }
}

/// A target that keeps each release in a folder named after its tag, and the
/// latest index beside those folders. Keys are `/`-separated and relative to
/// the target.
pub(super) trait Storage: Display {
    fn get(&self, key: &str) -> Result<Option<String>>;
    fn put(&self, key: &str, path: &Path, caching: Caching) -> Result<()>;
    /// The names of the folders at the top of the target.
    fn folders(&self) -> Result<Vec<String>>;
    fn delete_folder(&self, name: &str) -> Result<()>;
    /// The path of `key` under the URL the target is served from.
    fn public_path(&self, key: &str) -> String;
}

#[derive(Clone, Copy)]
pub(super) enum Caching {
    /// A file of a release, which never changes.
    Release,
    /// The latest index, replaced by every release.
    Latest,
}

pub(super) struct Files {
    storage: Box<dyn Storage>,
    public_url: Option<Url>,
}

impl Files {
    fn download_url(&self, tag: &str, name: &str) -> Result<Url> {
        let mut url = self
            .public_url
            .clone()
            .context("--public-url is required to link the release from its index")?;
        url.path_segments_mut()
            .expect("http URLs have path segments")
            .pop_if_empty()
            .extend(
                self.storage
                    .public_path(&format!("{tag}/{name}"))
                    .split('/'),
            );
        Ok(url)
    }

    pub fn upload(&self, tag: &str, files: &[&Path], index: Option<&Path>) -> Result<()> {
        for path in files.iter().copied().chain(index) {
            self.storage.put(
                &format!("{tag}/{}", file_name(path)?),
                path,
                Caching::Release,
            )?;
        }
        // The latest index goes last, so it never points at files still uploading.
        if let Some(index) = index {
            self.storage
                .put(file_name(index)?, index, Caching::Latest)?;
        }
        info!(tag, to = %self.storage, "uploaded the release");
        Ok(())
    }

    /// Deletes all but the newest `keep` stable releases and the newest `keep` prereleases.
    pub fn prune(&self, keep: NonZeroUsize) -> Result<()> {
        let mut releases: Vec<_> = self
            .storage
            .folders()?
            .into_iter()
            .filter_map(|tag| Some((Version::parse(tag.trim_start_matches('v')).ok()?, tag)))
            .collect();
        releases.sort_by(|a, b| b.0.cmp(&a.0));
        let (stable, prereleases): (Vec<_>, Vec<_>) = releases
            .into_iter()
            .partition(|(version, _)| version.pre.is_empty());
        for (_, tag) in [stable, prereleases]
            .into_iter()
            .flat_map(|channel| channel.into_iter().skip(keep.get()))
        {
            self.storage.delete_folder(&tag)?;
            info!(tag, "pruned an old release");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(tags: &[&str], keep: usize) -> Vec<String> {
        let root = tempfile::tempdir().unwrap();
        for tag in tags {
            std::fs::create_dir(root.path().join(tag)).unwrap();
        }
        let files = Files {
            storage: Box::new(Directory::new(root.path().to_owned())),
            public_url: None,
        };
        files.prune(NonZeroUsize::new(keep).unwrap()).unwrap();
        let mut folders = files.storage.folders().unwrap();
        folders.sort();
        folders
    }

    #[test]
    fn prereleases_do_not_push_out_stable_releases() {
        assert_eq!(
            kept(
                &[
                    "v1.7.1",
                    "v1.7.2",
                    "v1.8.0",
                    "v1.9.0-dev.1",
                    "v1.9.0-dev.2",
                    "v1.9.0-dev.3",
                ],
                2,
            ),
            ["v1.7.2", "v1.8.0", "v1.9.0-dev.2", "v1.9.0-dev.3"]
        );
    }

    #[test]
    fn stable_releases_do_not_push_out_prereleases() {
        assert_eq!(
            kept(&["v1.0.0-dev.1", "v1.0.0", "v1.1.0", "media"], 1),
            ["media", "v1.0.0-dev.1", "v1.1.0"]
        );
    }
}
