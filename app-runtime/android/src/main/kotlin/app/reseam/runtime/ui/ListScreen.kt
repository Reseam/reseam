// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.app.Dialog
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ListView

/**
 * A full-screen list over the activity its [Ui] was made for: a top bar, a search field, and rows
 * in groups. The search keeps the rows whose text contains the query, and the groups that still
 * have one. Only the rows on screen exist as views, so a list can hold thousands.
 */
class ListScreen
internal constructor(
    private val ui: Ui,
    private val title: CharSequence?,
    private val searchHint: CharSequence?,
) {
    /** How a [group] of entries becomes rows. */
    interface Rows<T> {
        /** The text the search looks in for [entry], such as its title and supporting text. */
        fun text(entry: T): CharSequence

        /**
         * Fills [row] for [entry]. The row arrives empty, and may have shown another entry before.
         */
        fun bind(entry: T, row: ListItem)
    }

    private val groups = mutableListOf<ListGroup>()
    private var dismissed: Runnable? = null
    private var adapter: ListRowsAdapter? = null
    private var query = ""

    /**
     * Adds [items] as one group under [label], or without a heading when it is null. An open screen
     * shows it at once.
     */
    fun group(label: CharSequence?, items: List<ListItem>): ListScreen =
        add(ListGroup.Items(label, items))

    /**
     * Adds [entries] as one group under [label], or without a heading when it is null. [rows] fills
     * a row for an entry only while it is on screen. An open screen shows it at once.
     */
    fun <T> group(label: CharSequence?, entries: List<T>, rows: Rows<T>): ListScreen =
        add(ListGroup.Entries(label, entries, rows))

    fun clear(): ListScreen = apply {
        groups.clear()
        refresh()
    }

    /**
     * Searches the entries again and fills the rows on screen again, after what they show changed.
     */
    fun refresh(): ListScreen = apply { adapter?.rows = placeRows(groups, query) }

    fun onDismiss(listener: Runnable): ListScreen = apply { dismissed = listener }

    fun show() {
        lateinit var dialog: Dialog
        dialog =
            fullScreenDialog(
                activity(ui.context),
                back = { dialog.dismiss() },
                closed = {
                    adapter = null
                    dismissed?.run()
                },
            )
        val adapter = ListRowsAdapter(ui).also { this.adapter = it }
        val list =
            ListView(ui.context).apply {
                divider = null
                selector = ColorDrawable(Color.TRANSPARENT)
                itemsCanFocus = true
                clipToPadding = false
                setPadding(
                    ui.px(Tokens.SPACE_LG),
                    0,
                    ui.px(Tokens.SPACE_LG),
                    ui.px(Tokens.SPACE_XXL),
                )
                this.adapter = adapter
            }
        query = ""
        val search =
            ui.searchBar(searchHint).apply {
                onQueryChange {
                    query = it
                    refresh()
                    list.setSelection(0)
                }
            }
        val page =
            PageLayout(ui).apply {
                addView(ui.topBar(title) { dialog.dismiss() }, matchWidth())
                addView(
                    search,
                    matchWidth().apply {
                        marginStart = ui.px(Tokens.SPACE_LG)
                        marginEnd = ui.px(Tokens.SPACE_LG)
                        bottomMargin = ui.px(Tokens.SPACE_SM)
                    },
                )
                addView(list, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
            }
        dialog.setContentView(page)
        checkNotNull(dialog.window) { "A dialog always owns a window" }
            .apply {
                setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
                paintSurface(ui)
            }
        refresh()
        dialog.show()
    }

    private fun add(group: ListGroup) = apply {
        groups += group
        refresh()
    }

    private fun matchWidth() =
        LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT,
        )
}
