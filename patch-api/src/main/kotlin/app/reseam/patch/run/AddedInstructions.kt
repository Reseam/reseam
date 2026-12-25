// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.patch.run

import app.reseam.patch.types.MethodEdit

/**
 * The instructions patches added to each method, followed through every later edit. A parameter
 * write among them belongs to a hook, so code added later reads the value it left, while a write
 * the app's own code makes leaves later code reading the parameter as the method was entered.
 */
internal class AddedInstructions(private val journal: RunJournal) {
    private val added = HashMap<UInt, List<Int>>()

    /** The sorted indices of [handle]'s added instructions. */
    fun of(handle: UInt): UIntArray = added[handle].orEmpty().map { it.toUInt() }.toUIntArray()

    fun relocated(handle: UInt, mapping: MethodEdit, kind: EditKind, removed: IntRange) {
        val moved =
            added[handle]
                .orEmpty()
                .filter { it !in removed }
                .map { mapping.instructions[it].toInt() }
        // An insertion's new instructions are those no original instruction moved to; the last
        // boundary marks the end of the body.
        val count = mapping.instructions.size - 1
        val inserted =
            if (kind == EditKind.INSERT) {
                val original = (0 until count).mapTo(HashSet()) { mapping.instructions[it].toInt() }
                (0 until mapping.instructions[count].toInt()).filter { it !in original }
            } else {
                emptyList()
            }
        keep(handle, (moved + inserted).sorted().ifEmpty { null })
    }

    fun bodyReplaced(handle: UInt) = keep(handle, null)

    private fun keep(handle: UInt, indices: List<Int>?) {
        val previous = added[handle]
        if (previous == indices) return
        journal.record { if (previous == null) added.remove(handle) else added[handle] = previous }
        if (indices == null) added.remove(handle) else added[handle] = indices
    }
}
