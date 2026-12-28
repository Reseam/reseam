// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

mod options;

use std::collections::HashSet;

use anyhow::{Context, Result};
use reseam_model::{
    InspectRequest, InstallMethod, LogLevel, PatchOutcome, PatchOutput, PatchRef, PatchRequest,
    PatchResult, PatchSelection, PatchStatus, RunEvent, SigningIdentity,
};
use reseam_sdk::{HostError, PreparedInspection};
use tracing::{debug, error, info, warn};

use self::options::with_options;
use crate::app::{PatchCommand, PatchRequestArgs};

pub fn run_patch(command: &PatchCommand) -> Result<()> {
    let apk = &command.request.apk;
    let output = if let Some(path) = &command.output {
        let archive = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("apks"));
        let path = path.display().to_string();
        if archive {
            PatchOutput::SplitArchive { path }
        } else {
            PatchOutput::SingleFile { path }
        }
    } else if let Some(path) = &command.output_dir {
        PatchOutput::SplitDir {
            path: path.display().to_string(),
        }
    } else {
        let stem = apk
            .file_stem()
            .context("invalid APK path")?
            .to_string_lossy();
        PatchOutput::Auto {
            path: apk
                .with_file_name(format!("{stem}-patched"))
                .display()
                .to_string(),
        }
    };

    let dry_run = command.request.dry_run;
    let outcome = run(
        request(&command.request, output),
        &command.request.option,
        log_event,
    )
    .map_err(|error| {
        if error.downcast_ref::<HostError>().is_some_and(|error| {
            matches!(
                error,
                HostError::Problem(reseam_model::Problem::SingleFileComponents { .. })
            )
        }) {
            error.context("use --output-dir or an .apks --output for split input")
        } else {
            error
        }
    })?;
    let count =
        |wanted: fn(&PatchResult) -> bool| outcome.results.iter().filter(|r| wanted(r)).count();
    info!(
        applied = count(|result| applied(result) && result.chosen()),
        dependencies = count(|result| applied(result) && !result.chosen()),
        skipped = count(|result| matches!(result.status, PatchStatus::Skipped { .. })),
        unmountable = count(|result| matches!(result.status, PatchStatus::Unmountable { .. })),
        failed = count(|result| matches!(result.status, PatchStatus::Failed { .. })),
        "patch run finished"
    );
    if let Some(abi) = outcome.native_abi {
        info!(%abi, "native libraries kept for one ABI");
    }
    if dry_run {
        info!("dry run: validation completed without applying patches");
    } else {
        info!(path = %outcome.output.path().display(), "patched output ready");
    }
    Ok(())
}

fn applied(result: &PatchResult) -> bool {
    matches!(result.status, PatchStatus::Applied)
}

/// Internal patches only show their problems unless debug logging is on.
fn log_event(event: RunEvent, hidden: &HashSet<PatchRef>) {
    match event {
        RunEvent::Info { message } => info!(message),
        RunEvent::PhaseStarted { phase } => info!(phase = phase.as_str(), "phase started"),
        RunEvent::PatchStarted { patch } if hidden.contains(&patch) => {
            debug!(%patch, "patch started");
        }
        RunEvent::PatchStarted { patch } => info!(%patch, "patch started"),
        RunEvent::PatchFinished { patch, status } => match status {
            PatchStatus::Applied if hidden.contains(&patch) => debug!(%patch, "patch applied"),
            PatchStatus::Applied => info!(%patch, "patch applied"),
            PatchStatus::Skipped { reason } => warn!(%patch, reason, "patch skipped"),
            PatchStatus::Unmountable { reason } => info!(%patch, reason, "patch left out of mount"),
            PatchStatus::Failed { reason } => error!(%patch, reason, "patch failed"),
        },
        RunEvent::PatchesReverted { patches } => {
            let patches: Vec<_> = patches.iter().map(ToString::to_string).collect();
            info!(?patches, "patches undone to run again");
        }
        RunEvent::PatchLog(entry) => match entry.level {
            LogLevel::Debug => debug!(patch = %entry.patch, "{}", entry.message),
            LogLevel::Info => info!(patch = %entry.patch, "{}", entry.message),
            LogLevel::Warn => warn!(patch = %entry.patch, "{}", entry.message),
        },
    }
}

pub(crate) fn request(args: &PatchRequestArgs, output: PatchOutput) -> PatchRequest {
    let selection = PatchSelection {
        preset: args.preset,
        enable: args.enable.clone(),
        disable: args.disable.clone(),
        ignore_versions: args.ignore_versions,
        profiles: (!args.profile.is_empty()).then(|| args.profile.iter().cloned().collect()),
        ..Default::default()
    };
    PatchRequest {
        apk_path: args.apk.display().to_string(),
        split_paths: args
            .split
            .iter()
            .map(|path| path.display().to_string())
            .collect(),
        bundle_paths: args
            .bundle
            .iter()
            .map(|path| path.display().to_string())
            .collect(),
        device_abis: args.abi.clone(),
        trust: args.trust.trust(),
        selection,
        output,
        signing: signing(args),
        dry_run: args.dry_run,
        install_method: if args.mount {
            InstallMethod::Mount
        } else {
            InstallMethod::Install
        },
        leave_out_failed: args.leave_out_failed,
        trace: args.trace,
    }
}

fn signing(args: &PatchRequestArgs) -> Option<SigningIdentity> {
    if let Some(path) = &args.keystore {
        return Some(SigningIdentity::Pkcs12 {
            path: path.display().to_string(),
            password: args.keystore_password.clone(),
        });
    }
    args.key
        .as_ref()
        .zip(args.cert.as_ref())
        .map(|(key, cert)| SigningIdentity::Files {
            key: key.display().to_string(),
            cert: cert.display().to_string(),
        })
}

/// Inspects the request's inputs, sets `options` (`PATCH.KEY=VALUE`) on the
/// patches they name, and runs it. `emit` also gets the references of the
/// run's hidden patches.
pub(crate) fn run(
    request: PatchRequest,
    options: &[String],
    mut emit: impl FnMut(RunEvent, &HashSet<PatchRef>),
) -> Result<PatchOutcome> {
    let prepared = PreparedInspection::open(&InspectRequest {
        apk_path: Some(request.apk_path.clone()),
        split_paths: request.split_paths.clone(),
        bundle_paths: request.bundle_paths.clone(),
        device_abis: request.device_abis.clone(),
        trust: request.trust.clone(),
    })?;
    let hidden: HashSet<PatchRef> = prepared
        .metadata()
        .patches
        .iter()
        .filter(|patch| patch.spec.hidden)
        .map(|patch| patch.spec.reference().clone())
        .collect();
    let request = PatchRequest {
        selection: with_options(request.selection, options, &prepared)?,
        ..request
    };
    Ok(prepared.patch(&request, |event| emit(event, &hidden))?)
}
