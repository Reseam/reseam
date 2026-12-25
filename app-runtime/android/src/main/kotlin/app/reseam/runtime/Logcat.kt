// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

/** What `logcat` prints for [args]; logd shows an app only the entries of its own uid. */
internal fun logcat(vararg args: String): String =
    ProcessBuilder("logcat", *args)
        .redirectErrorStream(true)
        .start()
        .inputStream
        .bufferedReader()
        .use {
            it.readText()
        }
