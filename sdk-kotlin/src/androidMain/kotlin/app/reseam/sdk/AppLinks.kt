// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.sdk

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.verify.domain.DomainVerificationManager
import android.content.pm.verify.domain.DomainVerificationUserState
import android.net.Uri
import android.os.Build
import android.provider.Settings

data class AppLinks(
    val packageName: String,
    val declared: Set<String>,
    val opening: Set<String>,
    val verified: Set<String>,
) {
    val settings: Intent
        get() =
            Intent(Settings.ACTION_APP_OPEN_BY_DEFAULT_SETTINGS, Uri.parse("package:$packageName"))
}

/** Null before Android 12 and when the app isn't installed. */
fun Context.appLinks(packageName: String): AppLinks? {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return null
    val state =
        try {
            getSystemService(DomainVerificationManager::class.java)
                .getDomainVerificationUserState(packageName)
        } catch (_: PackageManager.NameNotFoundException) {
            null
        } ?: return null
    val hosts = state.hostToStateMap
    fun having(vararg states: Int): Set<String> =
        if (state.isLinkHandlingAllowed) hosts.filterValues { it in states }.keys else emptySet()
    return AppLinks(
        packageName,
        hosts.keys,
        having(
            DomainVerificationUserState.DOMAIN_STATE_SELECTED,
            DomainVerificationUserState.DOMAIN_STATE_VERIFIED,
        ),
        having(DomainVerificationUserState.DOMAIN_STATE_VERIFIED),
    )
}

/** For a root shell. [replacing]'s verified links would still win, so they go off first. */
fun appLinksScript(packageName: String, replacing: String?): String =
    listOfNotNull(
            replacing?.let { "pm set-app-links-allowed --user current --package $it false" },
            "pm set-app-links-user-selection --user current --package $packageName true all",
            "pm set-app-links-allowed --user current --package $packageName true",
        )
        .joinToString("\n")
