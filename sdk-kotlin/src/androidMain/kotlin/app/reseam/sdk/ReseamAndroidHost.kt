// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.sdk

import app.reseam.patch.Device

/**
 * Supplies what the engine needs from its Android app: the loader of its patch runtime, and the
 * phone patches ask about.
 */
object ReseamAndroidHost {
    init {
        System.loadLibrary("reseam-sdk-native")
    }

    /**
     * Installs the parent for bundle class loaders before inspecting or applying bundles. The
     * loader must be able to load `reseam-patch-sdk` from the same engine version. Native
     * installation failures throw [IllegalStateException].
     */
    @JvmStatic external fun setClassLoader(classLoader: ClassLoader)

    /**
     * Installs the phone patches ask about through `PatchRuntime.device`, such as which apps are
     * installed; null removes it. Runs that start afterwards see the change. Without one, patches
     * see no device.
     */
    @JvmStatic external fun setDevice(device: Device?)
}
