// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

mod apk_file;
pub mod art_profile;
pub mod axml;
mod chunk;
pub mod compression;
mod container;
pub mod entry;
pub mod error;
pub mod resources;
pub use reseam_storage::{Bytes, ScratchDir};
mod res_value;
mod string_pool;
mod zip;

pub use apk_file::{
    ApkComponent, ApkFile, ApkWriteOptions, ApplicationIcon, DexSet, EntryReader, IconLayer,
    NativeLibrary, SignaturePolicy,
};
pub use axml::AxmlDocument;
pub use container::{ContainerFormat, Extraction, open_container, write_split_archive};
pub use error::{ApkError, Result};
pub use res_value::ResValue;
pub use resources::{ResourceScope, ResourceTable};
pub use string_pool::{StringEncoding, StringPool};
pub use zip::Compression;
