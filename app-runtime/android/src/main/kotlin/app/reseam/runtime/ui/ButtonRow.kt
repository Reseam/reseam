// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.view.View
import android.widget.LinearLayout

/**
 * Buttons side by side in equal shares, 12dp apart. When a label would not fit its share, as longer
 * translations often do, the end padding tightens from 24dp to 16dp before the buttons stack at
 * full width.
 */
class ButtonRow internal constructor(ui: Ui, buttons: List<View>) : LinearLayout(ui.context) {
    private val gap = ui.px(Tokens.SPACE_MD)
    private val roomy = ui.px(Tokens.SPACE_XXL)
    private val tight = ui.px(Tokens.SPACE_LG)
    private val inset = ui.px(Tokens.BUTTON_INSET)

    init {
        buttons.forEach { addView(it, LayoutParams(0, LayoutParams.WRAP_CONTENT)) }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        if (childCount == 0) {
            super.onMeasure(widthMeasureSpec, heightMeasureSpec)
            return
        }
        val share = (MeasureSpec.getSize(widthMeasureSpec) - gap * (childCount - 1)) / childCount
        val natural = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
        val widths =
            (0 until childCount).map { index ->
                getChildAt(index).run {
                    measure(natural, natural)
                    measuredWidth - paddingEnd
                }
            }
        val end = listOf(roomy, tight).firstOrNull { end -> widths.all { it + end <= share } }
        val fits = end != null
        setEndPadding(end ?: roomy)
        orientation = if (fits) HORIZONTAL else VERTICAL
        for (index in 0 until childCount) {
            val params = getChildAt(index).layoutParams as LayoutParams
            val between = if (index > 0) gap else 0
            params.width = if (fits) 0 else LayoutParams.MATCH_PARENT
            params.weight = if (fits) 1f else 0f
            params.marginStart = if (fits) between else 0
            params.topMargin = if (fits) 0 else maxOf(between - 2 * inset, 0)
            // Changing a margin in place leaves the resolved left and right margins stale, which
            // dropped the gap between side-by-side buttons.
            params.resolveLayoutDirection(layoutDirection)
        }
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
    }

    private fun setEndPadding(end: Int) {
        for (index in 0 until childCount) {
            getChildAt(index).run {
                if (paddingEnd != end) {
                    setPaddingRelative(paddingStart, paddingTop, end, paddingBottom)
                }
            }
        }
    }
}
