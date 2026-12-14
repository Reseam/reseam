// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

internal sealed interface ListGroup {
    val label: CharSequence?

    fun shown(query: String): List<ListRow>

    class Items(override val label: CharSequence?, private val items: List<ListItem>) : ListGroup {
        override fun shown(query: String) = items.filter { it.matches(query) }.map(ListRow::Item)
    }

    class Entries<T>(
        override val label: CharSequence?,
        private val entries: List<T>,
        private val rows: ListScreen.Rows<T>,
    ) : ListGroup {
        override fun shown(query: String) =
            entries
                .filter { query.isEmpty() || rows.text(it).contains(query, ignoreCase = true) }
                .map { ListRow.Entry(it, rows) }
    }
}

internal sealed interface ListRow {
    class Label(val text: CharSequence) : ListRow

    class Item(val item: ListItem) : ListRow

    class Entry<T>(private val entry: T, private val rows: ListScreen.Rows<T>) : ListRow {
        fun bind(item: ListItem) = rows.bind(entry, item)
    }
}

/**
 * A row in its place on the screen: [first] and [last] in its group round its corners. [apart]
 * marks the first row of a group without a label below another group, which needs the gap a label
 * gives.
 */
internal class PlacedRow(
    val row: ListRow,
    val first: Boolean,
    val last: Boolean,
    val apart: Boolean = false,
)

/** The rows of [groups] that match [query], each group under its label and only when it has one. */
internal fun placeRows(groups: List<ListGroup>, query: String): List<PlacedRow> =
    groups
        .map { it to it.shown(query) }
        .filter { (_, rows) -> rows.isNotEmpty() }
        .flatMapIndexed { position, (group, rows) ->
            val label =
                group.label?.let { PlacedRow(ListRow.Label(it), first = false, last = false) }
            val apart = position > 0 && label == null
            listOfNotNull(label) +
                rows.mapIndexed { index, row ->
                    PlacedRow(row, index == 0, index == rows.lastIndex, apart && index == 0)
                }
        }
