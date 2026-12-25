// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.content.Context
import android.view.View
import android.view.ViewGroup
import android.widget.AbsListView
import android.widget.BaseAdapter
import android.widget.FrameLayout
import android.widget.TextView

/** Views for placed rows, recycling labels and entry rows as the list scrolls. */
internal class ListRowsAdapter(private val ui: Ui) : BaseAdapter() {
    var rows: List<PlacedRow> = emptyList()
        set(value) {
            field = value
            notifyDataSetChanged()
        }

    override fun getCount() = rows.size

    override fun getItem(position: Int): Any = rows[position].row

    override fun getItemId(position: Int) = position.toLong()

    override fun areAllItemsEnabled() = false

    override fun isEnabled(position: Int) = false

    override fun getViewTypeCount() = 2

    override fun getItemViewType(position: Int) =
        when (rows[position].row) {
            is ListRow.Label -> LABEL
            is ListRow.Entry<*> -> ENTRY
            is ListRow.Item -> AbsListView.ITEM_VIEW_TYPE_IGNORE
        }

    override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
        val placed = rows[position]
        return when (val row = placed.row) {
            is ListRow.Label ->
                (convertView as RowSlot? ?: RowSlot(ui.context, ui.sectionLabel(null))).apply {
                    (content as TextView).text = row.text
                }
            is ListRow.Entry<*> ->
                (convertView as RowSlot? ?: RowSlot(ui.context, ui.listItem(null))).apply {
                    val item = content as ListItem
                    item.reset()
                    row.bind(item)
                    place(item, placed)
                }
            is ListRow.Item -> RowSlot(ui.context, row.item).apply { place(row.item, placed) }
        }
    }

    private fun RowSlot.place(item: ListItem, placed: PlacedRow) {
        val gap =
            when {
                placed.apart -> Tokens.SPACE_LG
                placed.first -> 0
                else -> Tokens.SPACE_XS
            }
        setPadding(0, ui.px(gap), 0, 0)
        item.setShape(placed.first, placed.last)
    }

    private companion object {
        const val LABEL = 0
        const val ENTRY = 1
    }
}

/** A row with the gap above it, which list rows can't take as a margin. */
private class RowSlot(context: Context, val content: View) : FrameLayout(context) {
    init {
        (content.parent as ViewGroup?)?.removeView(content)
        addView(content, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
        layoutParams =
            AbsListView.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
    }
}
