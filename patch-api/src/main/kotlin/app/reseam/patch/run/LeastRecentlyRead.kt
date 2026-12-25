// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.patch.run

/**
 * A map that keeps at most [capacity], counted by [weight], and drops the entries read longest ago.
 */
internal class LeastRecentlyRead<K, V>(private val capacity: Int, private val weight: (V) -> Int) :
    LinkedHashMap<K, V>(16, 0.75f, true) {
    private var total = 0

    override fun put(key: K, value: V): V? {
        val previous = super.put(key, value)
        total += weight(value) - (previous?.let(weight) ?: 0)
        val oldest = entries.iterator()
        while (total > capacity && oldest.hasNext()) {
            val entry = oldest.next()
            if (entry.key == key) continue
            total -= weight(entry.value)
            oldest.remove()
        }
        return previous
    }

    override fun remove(key: K): V? = super.remove(key)?.also { total -= weight(it) }

    override fun clear() {
        super.clear()
        total = 0
    }
}
