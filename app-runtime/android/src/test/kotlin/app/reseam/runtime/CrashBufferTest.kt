// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import kotlin.test.Test
import kotlin.test.assertEquals

class CrashBufferTest {
    // Shapes `logcat -b crash -d -v epoch` printed on Android 16 and 8.0.
    private val buffer =
        """
        --------- beginning of crash
                 1795871120.100  5900  5900 F libc    : Fatal signal 11 (SIGSEGV), code 0 (SI_USER) in tid 5900 (seam.crashprobe), pid 5900 (seam.crashprobe)
                 1795871120.162  5946  5946 F DEBUG   : *** *** *** *** *** *** *** *** *** *** *** *** *** *** *** ***
                 1795871120.162  5946  5946 F DEBUG   : Cmdline: app.reseam.crashprobe
                 1795871120.162  5946  5946 F DEBUG   : pid: 5900, tid: 5900, name: seam.crashprobe  >>> app.reseam.crashprobe <<<
                 1795871120.163  5946  5946 F DEBUG   : signal 11 (SIGSEGV), code 0 (SI_USER), fault addr --------
                 1795871125.780  6092  6092 E AndroidRuntime: FATAL EXCEPTION: main
                 1795871125.780  6092  6092 E AndroidRuntime: Process: app.reseam.crashprobe:remote, PID: 6092
                 1795871125.780  6092  6092 E AndroidRuntime: java.lang.IllegalStateException: crashprobe java crash
                 1795871125.781  6092  6092 E AndroidRuntime: 	at app.reseam.crashprobe.MainActivity.onCreate(MainActivity.java:22)
                 1795871130.236  6148  6148 F DEBUG   : *** *** *** *** *** *** *** *** *** *** *** *** *** *** *** ***
                 1795871130.236  6148  6148 F DEBUG   : pid: 6132, tid: 6132, name: rashprobe.other  >>> app.reseam.crashprobe <<<
                 1795871130.236  6148  6148 F DEBUG   : signal 6 (SIGABRT), code -1 (SI_QUEUE), fault addr --------
                 1795871135.000  6200  6200 E AndroidRuntime: FATAL EXCEPTION: main
                 1795871135.000  6200  6200 E AndroidRuntime: Process: app.reseam.crashprobe, PID: 6200
                 1795871135.000  6200  6200 E AndroidRuntime: java.lang.RuntimeException: caught by the handler
        """
            .trimIndent()

    @Test
    fun readsTheCrashesAfterTheMarkThatNoHandlerReported() {
        val native =
            BufferedCrash(
                CrashKind.NATIVE,
                1795871120162,
                5900,
                "app.reseam.crashprobe",
                "*** *** *** *** *** *** *** *** *** *** *** *** *** *** *** ***\n" +
                    "Cmdline: app.reseam.crashprobe\n" +
                    "pid: 5900, tid: 5900, name: seam.crashprobe  >>> app.reseam.crashprobe <<<\n" +
                    "signal 11 (SIGSEGV), code 0 (SI_USER), fault addr --------",
            )
        val java =
            BufferedCrash(
                CrashKind.JAVA,
                1795871125780,
                6092,
                "app.reseam.crashprobe:remote",
                "java.lang.IllegalStateException: crashprobe java crash\n" +
                    "\tat app.reseam.crashprobe.MainActivity.onCreate(MainActivity.java:22)",
            )
        val olderNative =
            BufferedCrash(
                CrashKind.NATIVE,
                1795871130236,
                6132,
                "app.reseam.crashprobe",
                "*** *** *** *** *** *** *** *** *** *** *** *** *** *** *** ***\n" +
                    "pid: 6132, tid: 6132, name: rashprobe.other  >>> app.reseam.crashprobe <<<\n" +
                    "signal 6 (SIGABRT), code -1 (SI_QUEUE), fault addr --------",
            )
        for ((since, expected) in
            listOf(
                0L to listOf(native, java, olderNative),
                1795871120162L to listOf(java, olderNative),
                1795871135000L to emptyList(),
            )) {
            assertEquals(
                CrashBufferRead(expected, 1795871135000),
                readCrashBuffer(buffer, since, handled = setOf(6200)),
                "since $since",
            )
        }
    }
}
