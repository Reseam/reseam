// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.graphics.Rect
import android.view.View
import android.view.ViewGroup
import android.widget.ScrollView
import app.reseam.runtime.ui.ListItem
import app.reseam.runtime.ui.Tokens

/** A built settings page: the view to show, the part of it that scrolls, and its setting rows. */
internal class BuiltPage(
    val view: View,
    val scroll: ScrollView,
    private val rows: Map<String, ListItem>,
) {
    /**
     * Scrolls the row of the setting [key] near the top once laid out, keeping its section label in
     * view when the row is close under it, and highlights it.
     */
    fun reveal(key: String) {
        val row = rows.getValue(key)
        scroll.onceLaidOut {
            val rowBounds = bounds(row)
            val groupTop = bounds(row.parent as View).top
            val margin = Tokens.px(context, Tokens.SPACE_LG.toFloat())
            val nearLabel = rowBounds.top - groupTop <= height / 3
            scrollTo(0, (if (nearLabel) groupTop else rowBounds.top) - margin)
            row.highlight()
        }
    }

    private fun bounds(view: View) =
        Rect().also {
            view.getDrawingRect(it)
            (scroll.getChildAt(0) as ViewGroup).offsetDescendantRectToMyCoords(view, it)
        }
}

/** Runs [action] after the next layout, when positions inside the scroll view are known. */
internal fun ScrollView.onceLaidOut(action: ScrollView.() -> Unit) {
    addOnLayoutChangeListener(
        object : View.OnLayoutChangeListener {
            override fun onLayoutChange(
                view: View,
                left: Int,
                top: Int,
                right: Int,
                bottom: Int,
                oldLeft: Int,
                oldTop: Int,
                oldRight: Int,
                oldBottom: Int,
            ) {
                view.removeOnLayoutChangeListener(this)
                action()
            }
        }
    )
}
