// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::process::Command;

use anyhow::{Context, Result, ensure};

use super::is_prerelease;

pub(super) fn commit_subjects(tag: &str) -> Result<String> {
    let range =
        previous_tag(tag).map_or_else(|| tag.to_owned(), |previous| format!("{previous}..{tag}"));
    git(&["log", "--no-merges", "--format=- %s", &range])
}

/// The tag before `tag`. A stable release passes over pre-releases, so its notes cover everything
/// since the last stable release.
fn previous_tag(tag: &str) -> Option<String> {
    std::iter::successors(tag_before(tag), |previous| tag_before(previous))
        .find(|previous| is_prerelease(tag) || !is_prerelease(previous))
}

fn tag_before(tag: &str) -> Option<String> {
    git(&["describe", "--tags", "--abbrev=0", &format!("{tag}^")])
        .ok()
        .map(|previous| previous.trim().to_owned())
}

/// The non-empty `parts` as Markdown paragraphs.
pub(super) fn paragraphs(parts: [&str; 2]) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn git(args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .context("failed to run git")?;
    ensure!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    String::from_utf8(output.stdout).context("git printed non-UTF-8 output")
}
