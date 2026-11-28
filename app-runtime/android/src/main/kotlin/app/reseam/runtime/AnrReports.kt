// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context

/** The ANRs among this app's process exits after a mark, and the time it read up to. */
internal data class AnrRead(val reports: List<CrashReport>, val until: Long)

/**
 * The app's processes that ended in an ANR after [since]. Their trace is the system's text dump,
 * whose `Subject:` line names the ANR; a native crash's exit trace is a binary tombstone, so native
 * crashes come from the crash buffer instead. Process exits are kept from Android 11.
 */
internal fun readAnrs(context: Context, since: Long): AnrRead {
    val exits =
        context
            .getSystemService(ActivityManager::class.java)
            .getHistoricalProcessExitReasons(context.packageName, 0, 0)
            .filter { it.timestamp > since }
    val reports =
        exits
            .filter { it.reason == ApplicationExitInfo.REASON_ANR }
            .map {
                CrashReport.of(
                    context,
                    CrashKind.ANR,
                    it.timestamp,
                    it.pid,
                    it.processName,
                    it.traceInputStream
                        ?.bufferedReader()
                        ?.use { trace -> trace.readText() }
                        .orEmpty(),
                    description = it.description,
                )
            }
    return AnrRead(reports, exits.maxOfOrNull { it.timestamp } ?: since)
}
