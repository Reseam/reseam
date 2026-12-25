// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.content.Context
import android.content.SharedPreferences
import android.os.Bundle
import java.io.File
import kotlin.concurrent.thread
import org.json.JSONObject

private const val WIRE_VERSION = 1
private val REPORT_LOCK = Any()

/**
 * Writes which settings the user changed to `no_backup/reseam-settings.json`, where Manager reads a
 * mounted build's as root, and hands them to Manager when it can be called. Does nothing while the
 * stored settings and the installed build stay the same.
 */
internal fun reportSettings(context: Context) {
    thread(name = "reseam-settings", isDaemon = true) {
        try {
            synchronized(REPORT_LOCK) { report(context) }
        } catch (_: Throwable) {
            // Reporting must never crash the app; the next start tries again.
        }
    }
}

private fun report(context: Context) {
    val stored = bundleNames(context).associateWith { prefs(context, it).all }
    val build = context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime
    val stamp = "$build:${stored.hashCode()}"
    val file = File(context.noBackupFilesDir, "reseam-settings.json")
    val last = if (file.exists()) JSONObject(file.readText()) else null
    if (last?.getString("stamp") == stamp && last.getBoolean("sent")) return
    val changed = JSONObject()
    stored.keys.forEach { changed.put(it, JSONObject(changedSettings(context, it))) }
    val sent = deliver(context, changed)
    val partial = File(file.path + ".tmp")
    partial.writeText(
        JSONObject().put("stamp", stamp).put("sent", sent).put("settings", changed).toString()
    )
    partial.renameTo(file)
}

/** Whether Manager was there to call. One that refuses the report isn't asked again. */
private fun deliver(context: Context, changed: JSONObject): Boolean {
    if (context.packageManager.resolveContentProvider(MANAGER_AUTHORITY, 0) == null) return false
    val extras =
        Bundle().apply {
            putInt("version", WIRE_VERSION)
            putString("settings", changed.toString())
        }
    try {
        context.contentResolver.call(MANAGER, "settings", null, extras)
    } catch (_: Exception) {}
    return true
}

private fun bundleNames(context: Context): List<String> =
    context.assets.list("reseam").orEmpty().filter {
        "settings.json" in context.assets.list("reseam/$it").orEmpty()
    }

private fun prefs(context: Context, bundle: String): SharedPreferences =
    context.getSharedPreferences("reseam.$bundle", Context.MODE_PRIVATE)

private fun changedSettings(context: Context, bundle: String): Map<String, String> {
    val stored = prefs(context, bundle)
    if (stored.all.isEmpty()) return emptyMap()
    val schema = SettingsSchema(JSONObject(readSchema(context, "reseam/$bundle/settings.json")))
    return Settings(context, bundle, schema).changed()
}
