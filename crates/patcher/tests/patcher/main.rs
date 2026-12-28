// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

#![expect(clippy::unwrap_used, reason = "fixture operations must succeed")]

mod access;
mod app_entry;
mod branches;
mod catalog_text;
mod common;
mod crash_reports;
mod emitted;
mod entry_hooks;
mod extension_bodies;
mod extensions;
mod files;
mod fingerprints;
mod points;
mod profiles;
mod queries;
mod react_packages;
mod resources;
mod runtime;
mod settings;
