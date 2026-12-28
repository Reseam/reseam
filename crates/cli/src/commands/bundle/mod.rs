// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

mod fetch;
mod init;

use std::collections::HashSet;

use anyhow::Result;
use reseam_model::{Compatibility, InspectRequest, OptionValue, PatchMetadata, PatchRef};
use reseam_sdk::authoring::{BundleKey, manifest_info, pack, sign};
use reseam_sdk::inspect;
use tracing::info;

pub use self::fetch::run_bundle_fetch;
pub use self::init::run_bundle_init;
use super::create_parent;
use crate::app::{
    BundleKeygenCommand, BundleListCommand, BundleManifestCommand, BundlePackCommand,
    BundlePubkeyCommand, BundleSignCommand,
};

pub fn run_bundle_list(command: &BundleListCommand) -> Result<()> {
    let response = inspect(&InspectRequest {
        apk_path: None,
        split_paths: Vec::new(),
        device_abis: Vec::new(),
        bundle_paths: vec![command.bundle.display().to_string()],
        trust: command.trust.trust(),
    })?;
    if command.json {
        println!("{}", serde_json::to_string_pretty(&response)?);
        return Ok(());
    }
    let bundle = &response.bundles[0];
    if let Some(problem) = &bundle.problem {
        anyhow::bail!("{problem}");
    }
    println!("bundle: {}", bundle.name);
    if !bundle.version.is_empty() {
        println!("version: {}", bundle.version);
    }
    if !bundle.author.is_empty() {
        println!("author: {}", bundle.author);
    }
    if !bundle.description.is_empty() {
        println!("description: {}", bundle.description);
    }
    if !bundle.license.is_empty() {
        println!("license: {}", bundle.license);
    }
    println!(
        "signer: {} ({})",
        bundle.public_key,
        if bundle.trusted {
            "trusted"
        } else {
            "untrusted"
        }
    );
    if command.verbose {
        println!("engine: {}", bundle.engine);
    }
    println!("files: {}", bundle.files.len());
    if command.verbose {
        for file in &bundle.files {
            println!("  {file}");
        }
    }
    println!();
    let hidden_references: HashSet<_> = response
        .patches
        .iter()
        .filter(|patch| patch.spec.hidden)
        .map(|patch| patch.spec.reference())
        .collect();
    for (index, patch) in response
        .patches
        .iter()
        .filter(|patch| !patch.spec.hidden)
        .enumerate()
    {
        print_patch(index, patch, &hidden_references);
    }
    let profiles: Vec<_> = response
        .patches
        .iter()
        .flat_map(|patch| {
            patch
                .spec
                .profiles
                .iter()
                .map(|profile| (&patch.spec, profile))
        })
        .collect();
    if !profiles.is_empty() {
        println!();
        println!("profiles:");
        for (host, profile) in profiles {
            println!(
                "  {}/{} - {}: {}",
                host.bundle, profile.key, profile.title, profile.description
            );
            println!("       packages: {}", packages(&host.compatibility));
        }
    }
    let hidden = response
        .patches
        .iter()
        .filter(|patch| patch.spec.hidden)
        .count();
    if hidden > 0 {
        println!();
        println!("{hidden} internal patch(es) run as dependencies and are not listed");
    }
    Ok(())
}

fn print_patch(index: usize, patch: &PatchMetadata, hidden: &HashSet<PatchRef>) {
    let spec = &patch.spec;
    println!(
        "  {:>3}. [{}] {} - {}",
        index + 1,
        if spec.enabled_by_default { "on" } else { "off" },
        spec.name,
        spec.description
    );
    println!("       id: {}", spec.reference().id);
    println!("       packages: {}", packages(&spec.compatibility));
    let dependencies: Vec<String> = spec
        .dependencies
        .iter()
        .filter(|reference| !hidden.contains(reference))
        .map(ToString::to_string)
        .collect();
    if !dependencies.is_empty() {
        println!("       depends: {}", dependencies.join(", "));
    }
    if !spec.options.is_empty() {
        println!("       options:");
        for option in &spec.options {
            println!(
                "         - {} ({:?}, {})",
                option.key,
                option.option_type,
                if option.required {
                    "required"
                } else {
                    "optional"
                }
            );
            if !option.presets.is_empty() {
                let presets: Vec<String> = option
                    .presets
                    .iter()
                    .map(|preset| format!("{} = {}", preset.label, preset_value(&preset.value)))
                    .collect();
                let custom = if option.allows_custom {
                    ", or another value"
                } else {
                    ""
                };
                println!("             presets: {}{custom}", presets.join(", "));
            }
        }
    }
}

/// The apps `compatibility` declares, each with the versions it names.
fn packages(compatibility: &Compatibility) -> String {
    let Compatibility::Packages { packages } = compatibility else {
        return "any app".to_owned();
    };
    let packages: Vec<String> = packages
        .iter()
        .map(|entry| {
            let versions: Vec<String> = entry
                .versions
                .iter()
                .cloned()
                .chain(
                    entry
                        .version_codes
                        .iter()
                        .map(|code| format!("code {code}")),
                )
                .collect();
            if versions.is_empty() {
                entry.package.clone()
            } else {
                format!("{} ({})", entry.package, versions.join(", "))
            }
        })
        .collect();
    packages.join(", ")
}

fn preset_value(value: &OptionValue) -> String {
    match value {
        OptionValue::TextList(items) => format!("[{}]", items.join(", ")),
        value => value.to_string(),
    }
}

pub fn run_bundle_keygen(command: &BundleKeygenCommand) -> Result<()> {
    create_parent(&command.out)?;
    let key = BundleKey::generate(&command.out)?;
    println!("Ed25519 keypair generated");
    println!("  private seed: {}", command.out.display());
    println!("  public key (hex): {}", hex::encode(key.public_key()));
    Ok(())
}

pub fn run_bundle_pubkey(command: &BundlePubkeyCommand) -> Result<()> {
    println!(
        "{}",
        hex::encode(BundleKey::read(&command.key)?.public_key())
    );
    Ok(())
}

pub fn run_bundle_pack(command: &BundlePackCommand) -> Result<()> {
    let key = command.key.as_deref().map(BundleKey::read).transpose()?;
    create_parent(&command.out)?;
    pack(
        &command.dir,
        command.version.as_deref(),
        key.as_ref(),
        &command.out,
    )?;
    if key.is_some() {
        info!(out = %command.out.display(), "bundle packed and signed");
    } else {
        info!(out = %command.out.display(), "bundle packed unsigned");
    }
    Ok(())
}

pub fn run_bundle_sign(command: &BundleSignCommand) -> Result<()> {
    let key = BundleKey::read(&command.key)?;
    create_parent(&command.out)?;
    sign(&command.bundle, &key, &command.out)?;
    info!(out = %command.out.display(), "bundle signed");
    Ok(())
}

pub fn run_bundle_manifest(command: &BundleManifestCommand) -> Result<()> {
    println!("{}", serde_json::to_string(&manifest_info(&command.path)?)?);
    Ok(())
}
