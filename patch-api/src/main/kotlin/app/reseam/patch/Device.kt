// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.patch

/** The phone a patch runs on, when the engine runs on one, as it does in Reseam Manager. */
interface Device {
    /**
     * The installed app with [packageName], or null when the phone has none it lets the host see.
     */
    fun installedPackage(packageName: String): InstalledPackage?
}

/** An app installed on the [Device]. */
class InstalledPackage(
    val versionCode: Long,
    val versionName: String?,
    /** When it was first installed, in milliseconds since the epoch. */
    val firstInstallTime: Long,
    /** When it was last installed or updated, in milliseconds since the epoch. */
    val lastUpdateTime: Long,
    /** The `<meta-data>` of its `<application>` that hold text. */
    val metaData: Map<String, String>,
)
