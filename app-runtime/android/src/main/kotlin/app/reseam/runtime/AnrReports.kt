// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context

/** The ANRs among this app's process exits after a mark, and the time it read up to. */
internal data class AnrRead(val reports: List<CrashReport>, val until: Long)

/**
 * The app's processes that ended after [since] having had an ANR. Their trace is the system's text
 * dump, whose `Subject:` line names the ANR. The system keeps that dump with the exit however the
 * process then ended, so an ANR the user swiped away or force-stopped ends as REASON_USER_REQUESTED
 * with it. The only other trace an exit carries is a native crash's binary tombstone, so native
 * crashes come from the crash buffer instead. Process exits are kept from Android 11.
 */
internal fun readAnrs(context: Context, since: Long): AnrRead {
    val exits =
        context
            .getSystemService(ActivityManager::class.java)
            .getHistoricalProcessExitReasons(context.packageName, 0, 0)
            .filter { it.timestamp > since }
    val reports = exits.mapNotNull { exit ->
        val trace =
            if (exit.reason == ApplicationExitInfo.REASON_CRASH_NATIVE) null
            else exit.traceInputStream?.bufferedReader()?.use { it.readText() }
        if (trace == null && exit.reason != ApplicationExitInfo.REASON_ANR) return@mapNotNull null
        CrashReport.of(
            context,
            CrashKind.ANR,
            exit.timestamp,
            exit.pid,
            exit.processName,
            trace.orEmpty(),
            description = exit.description,
        )
    }
    return AnrRead(reports, exits.maxOfOrNull { it.timestamp } ?: since)
}
