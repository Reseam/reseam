// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.view.View
import android.widget.LinearLayout

class ItemGroup internal constructor(private val ui: Ui) : LinearLayout(ui.context) {
    init {
        orientation = VERTICAL
    }

    /** Puts a section label above the rows, which hides with them. */
    internal fun label(text: CharSequence): ItemGroup = apply { addView(ui.sectionLabel(text), 0) }

    /** Puts a section label above the rows with [action] at its end, on the label's baseline. */
    internal fun label(text: CharSequence, action: View): ItemGroup = apply {
        val row =
            LinearLayout(ui.context).apply {
                addView(ui.sectionLabel(text), LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
                addView(action)
            }
        addView(row, 0)
    }

    fun add(item: ListItem): ItemGroup = apply {
        addView(item, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
        arrange()
    }

    /** Joins the rows shown into one rounded block, and hides the group while none shows. */
    internal fun arrange() {
        val shown =
            (0 until childCount).map(::getChildAt).filterIsInstance<ListItem>().filter {
                it.visibility != GONE
            }
        shown.forEachIndexed { index, item ->
            item.layoutParams =
                (item.layoutParams as LayoutParams).apply {
                    topMargin = if (index == 0) 0 else ui.px(Tokens.SPACE_XS)
                }
            item.setShape(first = index == 0, last = index == shown.lastIndex)
        }
        visibility = if (shown.isEmpty()) GONE else VISIBLE
    }
}

internal fun ListItem.show(shown: Boolean) {
    visibility = if (shown) View.VISIBLE else View.GONE
    (parent as? ItemGroup)?.arrange()
}
