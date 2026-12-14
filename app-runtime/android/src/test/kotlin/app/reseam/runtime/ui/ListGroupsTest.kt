// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import kotlin.test.Test
import kotlin.test.assertEquals

class ListGroupsTest {
    private val rows =
        object : ListScreen.Rows<String> {
            override fun text(entry: String) = entry

            override fun bind(entry: String, row: ListItem) = Unit
        }

    private fun group(label: String?, vararg entries: String) =
        ListGroup.Entries(label, entries.toList(), rows)

    private fun apart(groups: List<ListGroup>, query: String = "") =
        placeRows(groups, query).map { it.apart }

    @Test
    fun anUnlabelledGroupBelowAnotherStandsApart() {
        val groups = listOf(group(null, "write"), group(null, "notice"), group("Reviews", "a", "b"))

        assertEquals(listOf(false, true, false, false, false), apart(groups))
    }

    @Test
    fun theFirstGroupShownStandsApartFromNothing() {
        val groups = listOf(group(null, "write"), group(null, "notice", "rules"))

        assertEquals(listOf(false), apart(groups, query = "notice"))
    }
}
