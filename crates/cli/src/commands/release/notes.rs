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

/// `notes` with `line` below the heading they start with, or first when they start with none.
pub(super) fn below_title(line: &str, notes: &str) -> String {
    let notes = notes.trim_start();
    let (title, rest) = if notes.starts_with('#') {
        notes.split_once('\n').unwrap_or((notes, ""))
    } else {
        ("", notes)
    };
    paragraphs([&paragraphs([title.trim_end(), line]), rest.trim_start()])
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

#[cfg(test)]
mod tests {
    use super::below_title;

    #[test]
    fn the_line_goes_below_a_leading_heading() {
        assert_eq!(
            below_title("[Add](u)", "# [1.0.0](c) (d)\n\n\n### Fixes\n\n* a\n"),
            "# [1.0.0](c) (d)\n\n[Add](u)\n\n### Fixes\n\n* a\n"
        );
        assert_eq!(below_title("[Add](u)", "# 1.0.0"), "# 1.0.0\n\n[Add](u)");
    }

    #[test]
    fn the_line_comes_first_without_a_heading() {
        assert_eq!(
            below_title("[Add](u)", "- fix: a\n"),
            "[Add](u)\n\n- fix: a\n"
        );
        assert_eq!(below_title("[Add](u)", ""), "[Add](u)");
    }
}
