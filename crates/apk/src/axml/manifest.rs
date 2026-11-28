// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::borrow::Cow;

use super::AxmlDocument;
use super::android_attrs::{
    ATTR_AUTHORITIES, ATTR_EXPORTED, ATTR_EXTRACT_NATIVE_LIBS, ATTR_INIT_ORDER,
    ATTR_MIN_SDK_VERSION, ATTR_MULTI_ARCH, ATTR_NAME, ATTR_SPLIT_NAME, ATTR_SPLIT_TYPES,
    ATTR_VERSION_CODE, ATTR_VERSION_NAME,
};
use super::element_end;
use crate::res_value::ResValue;

impl AxmlDocument {
    pub fn package_name(&self) -> Option<Cow<'_, str>> {
        self.attribute_named(self.root()?, "package")
            .and_then(|attr| self.attribute_string(attr))
    }

    /// `android:versionCode`, a signed 32-bit integer like Android's `PackageInfo.versionCode`.
    pub fn version_code(&self) -> Option<i32> {
        self.attribute(self.root()?, ATTR_VERSION_CODE)?
            .value
            .as_signed_int()
    }

    pub fn version_name(&self) -> Option<Cow<'_, str>> {
        self.attribute(self.root()?, ATTR_VERSION_NAME)
            .and_then(|attr| self.attribute_string(attr))
    }

    pub fn split_name(&self) -> Option<Cow<'_, str>> {
        let root = self.root()?;
        self.attribute(root, ATTR_SPLIT_NAME)
            .or_else(|| self.attribute_named(root, "split"))
            .and_then(|attr| self.attribute_string(attr))
    }

    /// `android:splitTypes`, the split types a split provides, such as
    /// `base__abi` for the base module's native libraries of one ABI.
    pub fn split_types(&self) -> Vec<String> {
        self.root()
            .and_then(|root| self.attribute(root, ATTR_SPLIT_TYPES))
            .and_then(|attr| self.attribute_string(attr))
            .map(|types| {
                types
                    .split(',')
                    .filter(|split_type| !split_type.is_empty())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `<application android:multiArch>`: the app loads native code for every
    /// ABI the device runs instead of one.
    pub fn multi_arch(&self) -> bool {
        self.find_element("application")
            .and_then(|application| self.attribute(application, ATTR_MULTI_ARCH))
            .and_then(|attr| attr.value.as_bool())
            .unwrap_or(false)
    }

    /// `<application android:extractNativeLibs>`: the installer copies the native libraries
    /// out of the APK, and the app loads those copies. Android's default is true.
    pub fn extract_native_libs(&self) -> bool {
        self.find_element("application")
            .and_then(|application| self.attribute(application, ATTR_EXTRACT_NATIVE_LIBS))
            .and_then(|attr| attr.value.as_bool())
            .unwrap_or(true)
    }

    /// `<application android:name>` as written, possibly relative to the package.
    pub fn application_name(&self) -> Option<Cow<'_, str>> {
        self.attribute(self.find_element("application")?, ATTR_NAME)
            .and_then(|attr| self.attribute_string(attr))
    }

    /// `name`, a class a manifest names, with the package Android completes a
    /// relative name with: `.Main` and `Main` become `<package>.Main`.
    pub fn qualified_class_name(&self, name: &str) -> String {
        match self.package_name() {
            Some(package) if name.starts_with('.') => format!("{package}{name}"),
            Some(package) if !name.contains('.') => format!("{package}.{name}"),
            _ => name.to_owned(),
        }
    }

    pub fn min_sdk_version(&self) -> Option<u32> {
        let uses_sdk = self.find_element("uses-sdk")?;
        self.attribute(uses_sdk, ATTR_MIN_SDK_VERSION)?
            .value
            .as_int()
    }

    pub fn set_version_code(&mut self, code: i32) -> bool {
        self.root()
            .is_some_and(|root| self.set_attribute(root, ATTR_VERSION_CODE, ResValue::int(code)))
    }

    pub fn set_version_name(&mut self, name: &str) -> bool {
        let value = ResValue::string(self.intern_string(name));
        self.root()
            .is_some_and(|root| self.set_attribute(root, ATTR_VERSION_NAME, value))
    }

    pub fn set_min_sdk(&mut self, sdk: u32) -> bool {
        self.find_element("uses-sdk").is_some_and(|element| {
            self.set_attribute(element, ATTR_MIN_SDK_VERSION, ResValue::int(sdk as i32))
        })
    }

    pub fn add_permission(&mut self, permission: &str) -> bool {
        let Some(root) = self.root() else {
            return false;
        };
        let attr = self.make_string_attribute("name", ATTR_NAME, permission);
        self.append_child_element(root, "uses-permission", vec![attr])
    }

    /// Declares the app-private content provider class `name` at `authority`. Android creates
    /// providers by descending `init_order` before `Application.onCreate`.
    pub fn add_provider(&mut self, name: &str, authority: &str, init_order: i32) -> bool {
        let Some(application) = self.find_element("application") else {
            return false;
        };
        let attrs = vec![
            self.make_string_attribute("name", ATTR_NAME, name),
            self.make_string_attribute("authorities", ATTR_AUTHORITIES, authority),
            self.make_attribute("exported", ATTR_EXPORTED, ResValue::boolean(false)),
            self.make_attribute("initOrder", ATTR_INIT_ORDER, ResValue::int(init_order)),
        ];
        self.append_child_element(application, "provider", attrs)
    }

    /// Lets the app see the provider at `authority`, which Android 11 hides from it otherwise.
    pub fn add_provider_query(&mut self, authority: &str) -> bool {
        let Some(root) = self.root() else {
            return false;
        };
        let queries = if let Some(queries) = self.find_element("queries") {
            queries
        } else {
            let Some(end) = element_end(self.events(), root) else {
                return false;
            };
            if !self.append_child_element(root, "queries", Vec::new()) {
                return false;
            }
            end
        };
        let attr = self.make_string_attribute("authorities", ATTR_AUTHORITIES, authority);
        self.append_child_element(queries, "provider", vec![attr])
    }
}
