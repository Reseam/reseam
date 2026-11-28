// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.content.Context
import android.net.Uri
import java.io.File
import java.io.RandomAccessFile
import org.json.JSONObject

/**
 * Reports not yet handed to Reseam Manager, one single-line JSON file each under
 * `no_backup/reseam-crashes`. A file appears under its final name only once complete, so a process
 * killed while writing one leaves nothing that a later send fails to read.
 */
internal class CrashOutbox(private val context: Context) {
    private val dir = File(context.noBackupFilesDir, "reseam-crashes")

    /**
     * Runs [block] while no other thread or process of the app uses the outbox or its marks: each
     * process of a mounted build starts its own reporter.
     */
    fun <T> locked(block: () -> T): T =
        synchronized(LOCK) {
            if (holding) return block()
            dir.mkdirs()
            RandomAccessFile(File(dir, "lock"), "rw").use {
                it.channel.lock()
                holding = true
                try {
                    block()
                } finally {
                    holding = false
                }
            }
        }

    fun add(report: CrashReport) = locked {
        val name = "${report.time}-${report.pid}-${report.kind.wire}"
        val partial = File(dir, "$name.tmp")
        partial.writeText(report.toJson().toString())
        partial.renameTo(File(dir, "$name$SUFFIX"))
        pending().dropLast(KEPT).forEach { it.delete() }
    }

    /** Sends the pending reports oldest first, stopping at the first Manager does not take. */
    fun send() = locked {
        for (file in pending()) {
            if (!deliver(CrashReport.fromJson(JSONObject(file.readText())))) break
            file.delete()
        }
    }

    private fun pending(): List<File> =
        dir.listFiles { file -> file.name.endsWith(SUFFIX) }.orEmpty().sortedBy { it.name }

    private fun deliver(report: CrashReport): Boolean =
        try {
            context.contentResolver.call(MANAGER, "report", null, report.toBundle())
            true
        } catch (_: Exception) {
            false
        }

    private companion object {
        val LOCK = Any()
        // Java file locks belong to the process, so a nested lock() of this thread would throw.
        var holding = false
        const val SUFFIX = ".json"
        const val KEPT = 10
        val MANAGER: Uri = Uri.parse("content://app.reseam.manager.crashes")
    }
}
