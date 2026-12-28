// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! A profile's key and text, read from the profile object a settings host lists.

use jni::Env;
use jni::objects::JObject;

use super::jni_values::string;
use super::jvm::jvm_err;
use super::patch_text::{StringTables, Text};
use crate::error::Result;
use crate::patch::ProfileSpec;

pub(in crate::bridge) struct ReadProfile {
    pub(in crate::bridge) key: String,
    pub(in crate::bridge) title: Text,
    pub(in crate::bridge) description: Text,
}

pub(in crate::bridge) fn read_profile(
    env: &mut Env<'_>,
    tables: &mut StringTables<'_>,
    profile: &JObject<'_>,
) -> Result<ReadProfile> {
    let key = string(env, profile, "getKey")?;
    if key == ProfileSpec::EVERYTHING_ON {
        return Err(jvm_err(format!(
            "profile key '{key}' is the engine's own; give the profile another"
        )));
    }
    Ok(ReadProfile {
        key,
        title: tables.required(env, profile, "getTitle")?,
        description: tables.required(env, profile, "getDescription")?,
    })
}
