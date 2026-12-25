// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

/** A crash the crash log buffer holds: logd gives an app only the entries of its own uid. */
internal data class BufferedCrash(
    val kind: CrashKind,
    val time: Long,
    val pid: Int,
    val process: String,
    val trace: String,
)

/** What one read of the crash buffer found after a mark, and the time it read up to. */
internal data class CrashBufferRead(val crashes: List<BufferedCrash>, val until: Long)

private data class LogLine(val time: Long, val pid: Int, val tag: String, val message: String)

private val LINE = Regex("""^\s*(\d+)\.(\d{3})\s+(\d+)\s+\d+\s+[VDIWEFS]\s+(.*?)\s*: ?(.*)$""")
private val NATIVE_PROCESS = Regex("""^pid: (\d+), tid: \d+, name: .*>>> (.+) <<<$""")
private val JAVA_PROCESS = Regex("""^Process: (.+), PID: (\d+)$""")

/**
 * The crashes in `logcat -b crash -d -v epoch` [output] logged after [since]: the tombstone
 * crash_dump logs under `DEBUG`, from its own pid, for a native crash, and the stack Android logs
 * under `AndroidRuntime` for a Java crash, unless its process is [handled] since the handler
 * reported it already.
 */
internal fun readCrashBuffer(output: String, since: Long, handled: Set<Int>): CrashBufferRead {
    val lines = output.lineSequence().mapNotNull(::logLine).filter { it.time > since }.toList()
    val blocks = lines.groupBy { it.tag to it.pid }
    val crashes = blocks.mapNotNull { (key, block) ->
        when (key.first) {
            "DEBUG" -> nativeCrash(block)
            "AndroidRuntime" -> javaCrash(block)?.takeUnless { it.pid in handled }
            else -> null
        }
    }
    return CrashBufferRead(crashes.sortedBy { it.time }, lines.maxOfOrNull { it.time } ?: since)
}

private fun logLine(line: String): LogLine? {
    val match = LINE.matchEntire(line) ?: return null
    val (seconds, millis, pid, tag, message) = match.destructured
    return LogLine(seconds.toLong() * 1000 + millis.toLong(), pid.toInt(), tag, message)
}

private fun nativeCrash(block: List<LogLine>): BufferedCrash? {
    val process =
        block.firstNotNullOfOrNull { NATIVE_PROCESS.matchEntire(it.message) } ?: return null
    return BufferedCrash(
        CrashKind.NATIVE,
        block.first().time,
        process.groupValues[1].toInt(),
        process.groupValues[2],
        block.joinToString("\n") { it.message },
    )
}

private fun javaCrash(block: List<LogLine>): BufferedCrash? {
    val (header, process) =
        block.withIndex().firstNotNullOfOrNull { (index, line) ->
            JAVA_PROCESS.matchEntire(line.message)?.let { index to it }
        } ?: return null
    return BufferedCrash(
        CrashKind.JAVA,
        block.first().time,
        process.groupValues[2].toInt(),
        process.groupValues[1],
        block.drop(header + 1).joinToString("\n") { it.message },
    )
}
