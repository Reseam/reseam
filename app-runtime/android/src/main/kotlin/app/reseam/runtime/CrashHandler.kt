// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.app.Application
import android.content.Context
import android.os.Build
import android.os.Process
import java.io.File
import kotlin.system.exitProcess

/**
 * Reports a Java crash, with the process's recent log, before the handler it replaced ends the
 * process as it would have.
 */
internal class CrashHandler(
    private val context: Context,
    private val previous: Thread.UncaughtExceptionHandler?,
) : Thread.UncaughtExceptionHandler {
    override fun uncaughtException(thread: Thread, error: Throwable) {
        try {
            report(error)
        } catch (_: Throwable) {
            // A failed report must not change how the crash ends the process.
        }
        previous?.uncaughtException(thread, error)
            ?: run {
                Process.killProcess(Process.myPid())
                exitProcess(10)
            }
    }

    private fun report(error: Throwable) {
        val pid = Process.myPid()
        val report =
            CrashReport.of(
                context,
                CrashKind.JAVA,
                System.currentTimeMillis(),
                pid,
                processName(),
                error.stackTraceToString(),
                log = logcat("-d", "-t", "2000", "--pid", pid.toString()),
            )
        val outbox = CrashOutbox(context)
        outbox.locked {
            outbox.add(report)
            CrashMarks.handled(context, pid)
            outbox.send()
        }
    }

    private fun processName(): String =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) Application.getProcessName()
        else File("/proc/self/cmdline").readText().substringBefore('\u0000')
}
