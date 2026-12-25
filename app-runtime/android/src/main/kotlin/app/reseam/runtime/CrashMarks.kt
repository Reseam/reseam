// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.content.Context
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/**
 * How far earlier crashes have been read, so each reaches Manager once: the time of the last
 * crash-buffer entry and process exit read, and the processes whose Java crash the handler caught
 * itself, whose crash-buffer copy is skipped. Callers hold [CrashOutbox.locked].
 */
internal data class CrashMarks(val crashBuffer: Long, val exits: Long, val handled: Set<Int>) {
    fun toJson(): JSONObject =
        JSONObject()
            .put("crashBuffer", crashBuffer)
            .put("exits", exits)
            .put("handled", JSONArray(handled.toList()))

    companion object {
        private fun file(context: Context) =
            File(context.noBackupFilesDir, "reseam-crash-marks.json")

        /** Before the first read, crashes from before this build was installed are not its own. */
        fun read(context: Context): CrashMarks {
            val file = file(context)
            if (!file.exists()) {
                val installed =
                    context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime
                return CrashMarks(installed, installed, emptySet())
            }
            val json = JSONObject(file.readText())
            val handled = json.getJSONArray("handled")
            return CrashMarks(
                json.getLong("crashBuffer"),
                json.getLong("exits"),
                (0 until handled.length()).map(handled::getInt).toSet(),
            )
        }

        /**
         * Records reads up to [crashBuffer] and [exits]. They saw the [consumed] handled processes,
         * while a handler may have added another since.
         */
        fun advance(context: Context, crashBuffer: Long, exits: Long, consumed: Set<Int>) =
            write(context, CrashMarks(crashBuffer, exits, read(context).handled - consumed))

        fun handled(context: Context, pid: Int) =
            read(context).let { write(context, it.copy(handled = it.handled + pid)) }

        private fun write(context: Context, marks: CrashMarks) {
            val file = file(context)
            val partial = File(file.path + ".tmp")
            partial.writeText(marks.toJson().toString())
            partial.renameTo(file)
        }
    }
}
