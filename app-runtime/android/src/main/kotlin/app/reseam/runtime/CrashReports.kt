// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.net.Uri
import android.os.Build
import android.os.Process
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

/**
 * Hands the app's crashes to Reseam Manager. The engine starts it in every patched app: through
 * this provider, which Android creates before `Application.onCreate`, or in a mounted build, whose
 * manifest stays the installed app's, first in `Application.onCreate`. Crashes before that, and in
 * processes without it, are read from the system's logs on the next start.
 */
class CrashReports : ContentProvider() {
    override fun onCreate(): Boolean {
        start(context ?: return false)
        return true
    }

    override fun query(
        uri: Uri,
        projection: Array<out String>?,
        selection: String?,
        selectionArgs: Array<out String>?,
        sortOrder: String?,
    ): Cursor? = null

    override fun getType(uri: Uri): String? = null

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null

    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?) = 0

    override fun update(
        uri: Uri,
        values: ContentValues?,
        selection: String?,
        selectionArgs: Array<out String>?,
    ) = 0

    companion object {
        private val started = AtomicBoolean()

        /** Catches this process's Java crashes and sends what earlier processes left. */
        @JvmStatic
        fun start(context: Context) {
            if (!started.compareAndSet(false, true)) return
            val app = context.applicationContext ?: context
            Thread.setDefaultUncaughtExceptionHandler(
                CrashHandler(app, Thread.getDefaultUncaughtExceptionHandler())
            )
            thread(name = "reseam-crashes", isDaemon = true) {
                try {
                    val outbox = CrashOutbox(app)
                    collect(app, outbox)
                    outbox.send()
                } catch (_: Throwable) {
                    // Reporting must never crash the app; what is left is tried on the next start.
                }
            }
        }

        private fun collect(context: Context, outbox: CrashOutbox) = outbox.locked {
            val marks = CrashMarks.read(context)
            // This process's own crash belongs to its handler, even when it is logged before this
            // reads.
            val buffer =
                readCrashBuffer(
                    logcat("-b", "crash", "-d", "-v", "epoch"),
                    marks.crashBuffer,
                    marks.handled + Process.myPid(),
                )
            for (crash in buffer.crashes) {
                outbox.add(
                    CrashReport.of(
                        context,
                        crash.kind,
                        crash.time,
                        crash.pid,
                        crash.process,
                        crash.trace,
                    )
                )
            }
            val exits =
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    readAnrs(context, marks.exits).also { it.reports.forEach(outbox::add) }.until
                } else marks.exits
            CrashMarks.advance(context, buffer.until, exits, marks.handled)
        }
    }
}
