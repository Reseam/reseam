// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Finds a bundle's patches by reflection over the members its declaration
//! index names.

use jni::objects::{JClass, JObject, JValue, JValueOwned};
use jni::{Env, jni_sig, jni_str};

use super::jni_values::{object, string};
use super::jvm::{self, jvm_err};
use super::loader::PatchClasses;
use crate::bundle::index::{Declaration, MemberKind};
use crate::error::Result;

/// A patch object and the id it is declared under; an object declared under
/// several ids keeps the least.
pub(in crate::bridge) struct Found {
    pub(in crate::bridge) object: jni::objects::Global<JObject<'static>>,
    pub(in crate::bridge) declaration: String,
}

/// The patches `declarations` names in `class`, appended to `found` in index
/// order, which sets the input order of independent patches. Reflection
/// resolves each member as public, and a method as taking no arguments.
pub(in crate::bridge) fn read_declarations(
    env: &mut Env<'_>,
    class: &JClass<'_>,
    declarations: &[Declaration],
    classes: &PatchClasses<'_>,
    found: &mut Vec<Found>,
) -> Result<()> {
    for declaration in declarations {
        jvm::with_frame(env, |env| {
            let failed = |error: &dyn std::fmt::Display| {
                jvm_err(format!(
                    "patch declaration {} ({}.{}): {error}",
                    declaration.id, declaration.class_name, declaration.member
                ))
            };
            let member = member(env, class, declaration).map_err(|error| failed(&error))?;
            let owner = object(env, &member, "getDeclaringClass", "()Ljava/lang/Class;")?;
            if string(env, &owner, "getName")? != declaration.owner {
                return Err(failed(&format!("declared in {}", declaration.owner)));
            }
            let value =
                member_value(env, &member, declaration.kind).map_err(|error| failed(&error))?;
            if value.is_null() || !env.is_instance_of(&value, &classes.patch)? {
                return Err(jvm_err(format!(
                    "patch declaration {} did not return a ReseamPatch",
                    declaration.id
                )));
            }
            if !env.is_instance_of(&value, &classes.external)? {
                retain(env, found, &value, &declaration.id)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// The public field, or public method without parameters, `declaration` names.
fn member<'a>(
    env: &mut Env<'a>,
    class: &JClass<'_>,
    declaration: &Declaration,
) -> jni::errors::Result<JObject<'a>> {
    let name = env.new_string(&declaration.member)?;
    let null = JObject::null();
    match declaration.kind {
        MemberKind::Field => env.call_method(
            class,
            jni_str!("getField"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/reflect/Field;"),
            &[JValue::Object(&name)],
        ),
        MemberKind::Method => env.call_method(
            class,
            jni_str!("getMethod"),
            jni_sig!("(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;"),
            &[JValue::Object(&name), JValue::Object(&null)],
        ),
    }
    .and_then(JValueOwned::l)
}

/// The value of a static field, or of a static method called without arguments.
fn member_value<'a>(
    env: &mut Env<'a>,
    member: &JObject<'_>,
    kind: MemberKind,
) -> jni::errors::Result<JObject<'a>> {
    let null = JObject::null();
    match kind {
        MemberKind::Field => env.call_method(
            member,
            jni_str!("get"),
            jni_sig!("(Ljava/lang/Object;)Ljava/lang/Object;"),
            &[JValue::Object(&null)],
        ),
        MemberKind::Method => env.call_method(
            member,
            jni_str!("invoke"),
            jni_sig!("(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"),
            &[JValue::Object(&null), JValue::Object(&null)],
        ),
    }
    .and_then(JValueOwned::l)
}

fn retain(env: &Env<'_>, found: &mut Vec<Found>, object: &JObject<'_>, id: &str) -> Result<()> {
    for seen in found.iter_mut() {
        if env
            .is_same_object(seen.object.as_ref(), object)
            .map_err(|error| jvm_err(format!("compare patch {id}: {error}")))?
        {
            if id < seen.declaration.as_str() {
                id.clone_into(&mut seen.declaration);
            }
            return Ok(());
        }
    }
    found.push(Found {
        object: env
            .new_global_ref(object)
            .map_err(|error| jvm_err(format!("retain patch {id}: {error}")))?,
        declaration: id.to_owned(),
    });
    Ok(())
}
