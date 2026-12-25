// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.content.Context
import android.os.Build
import android.os.Bundle
import org.json.JSONObject

internal enum class CrashKind(val wire: String) {
    JAVA("java"),
    NATIVE("native"),
    ANR("anr"),
}

/**
 * One crash as Reseam Manager takes it. [trace] is plain text whose first line names a Java crash
 * and whose `signal` line names a native one; [log] is the process's own recent log, which only a
 * crash caught in the process has.
 */
internal data class CrashReport(
    val kind: CrashKind,
    val time: Long,
    val pid: Int,
    val process: String,
    val versionName: String?,
    val versionCode: Long,
    val trace: String,
    val log: String? = null,
    val description: String? = null,
) {
    fun toBundle() =
        Bundle().apply {
            putInt("version", WIRE_VERSION)
            putString("kind", kind.wire)
            putLong("time", time)
            putInt("pid", pid)
            putString("process", process)
            versionName?.let { putString("versionName", it) }
            putLong("versionCode", versionCode)
            putString("trace", trace)
            log?.let { putString("log", it) }
            description?.let { putString("description", it) }
        }

    fun toJson(): JSONObject =
        JSONObject()
            .put("kind", kind.wire)
            .put("time", time)
            .put("pid", pid)
            .put("process", process)
            .put("versionName", versionName)
            .put("versionCode", versionCode)
            .put("trace", trace)
            .put("log", log)
            .put("description", description)

    companion object {
        private const val WIRE_VERSION = 1

        // Bundle strings cross binder as UTF-16, so these keep a report near 200 KB.
        private const val TRACE_CHARS = 64 * 1024
        private const val LOG_CHARS = 32 * 1024

        fun of(
            context: Context,
            kind: CrashKind,
            time: Long,
            pid: Int,
            process: String,
            trace: String,
            log: String? = null,
            description: String? = null,
        ): CrashReport {
            val info = context.packageManager.getPackageInfo(context.packageName, 0)
            return CrashReport(
                kind,
                time,
                pid,
                process,
                info.versionName,
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) info.longVersionCode
                else @Suppress("DEPRECATION") info.versionCode.toLong(),
                head(trace),
                log?.takeLast(LOG_CHARS),
                description,
            )
        }

        fun fromJson(json: JSONObject) =
            CrashReport(
                CrashKind.entries.first { it.wire == json.getString("kind") },
                json.getLong("time"),
                json.getInt("pid"),
                json.getString("process"),
                json.optStringOrNull("versionName"),
                json.getLong("versionCode"),
                json.getString("trace"),
                json.optStringOrNull("log"),
                json.optStringOrNull("description"),
            )

        // The first lines name the crash, so a long trace loses its end.
        private fun head(trace: String) =
            if (trace.length <= TRACE_CHARS) trace
            else trace.take(TRACE_CHARS) + "\n… truncated (${trace.length - TRACE_CHARS} chars)"

        private fun JSONObject.optStringOrNull(name: String) =
            if (isNull(name)) null else getString(name)
    }
}
