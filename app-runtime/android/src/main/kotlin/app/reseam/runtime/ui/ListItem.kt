// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.animation.ArgbEvaluator
import android.animation.ValueAnimator
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout

class ListItem internal constructor(private val ui: Ui, title: CharSequence?) :
    LinearLayout(ui.context) {
    private val icon =
        ImageView(ui.context).apply {
            visibility = GONE
            importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        }
    private val titleView = ui.text(title, ui.type.bodyLarge, ui.colors.onSurface).alignToScreen()
    private val supportingView =
        ui.text("", ui.type.bodyMedium, ui.colors.onSurfaceVariant).alignToScreen().apply {
            visibility = GONE
        }
    private var trailingView: View? = null
    private val texts = LinearLayout(ui.context).apply { orientation = VERTICAL }
    private val belowViews = mutableListOf<View>()
    private var shape: Shape? = null
    private var fill: GradientDrawable? = null

    private data class Shape(val first: Boolean, val last: Boolean)

    init {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = ui.px(Tokens.LIST_ITEM)
        setPadding(
            ui.px(Tokens.SPACE_LG),
            ui.px(Tokens.SPACE_MD),
            ui.px(Tokens.SPACE_LG),
            ui.px(Tokens.SPACE_MD),
        )
        addView(
            icon,
            LayoutParams(ui.px(Tokens.ICON_MD), ui.px(Tokens.ICON_MD)).apply {
                marginEnd = ui.px(Tokens.SPACE_LG)
            },
        )
        texts.addView(titleView)
        if (title.isNullOrEmpty()) titleView.visibility = GONE
        texts.addView(
            supportingView,
            LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT).apply {
                topMargin = ui.px(Tokens.SPACE_XS)
            },
        )
        addView(texts, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
        setShape(true, true)
    }

    fun icon(image: VectorImage?): ListItem = apply {
        icon.setImageDrawable(
            image?.let { VectorIcon(it, ui.px(Tokens.ICON_MD), ui.colors.onSurfaceVariant) }
        )
        icon.visibility = if (image == null) GONE else VISIBLE
    }

    /** An empty title leaves the row to its supporting text and the views below. */
    fun title(value: CharSequence?): ListItem = apply {
        titleView.text = value
        titleView.visibility = if (value.isNullOrEmpty()) GONE else VISIBLE
    }

    internal fun matches(query: String): Boolean =
        query.isEmpty() ||
            titleView.text.contains(query, ignoreCase = true) ||
            supportingView.text.contains(query, ignoreCase = true)

    fun supporting(value: CharSequence?): ListItem = apply {
        supportingView.text = value
        supportingView.visibility = if (value.isNullOrEmpty()) GONE else VISIBLE
    }

    /** Replaces the trailing view; null removes it. */
    fun trailing(view: View?): ListItem = apply {
        trailingView?.let(::removeView)
        trailingView = view
        view?.let {
            it.setEnabledWithin(isEnabled)
            addView(
                it,
                LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT).apply {
                    marginStart = ui.px(Tokens.SPACE_LG)
                },
            )
        }
    }

    /**
     * Adds [view] under the title and supporting text, such as a control the row is about. It takes
     * input only while the row is enabled.
     */
    fun below(view: View): ListItem = apply {
        view.setEnabledWithin(isEnabled)
        belowViews += view
        texts.addView(view, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
    }

    fun chevron(): ListItem =
        trailing(ui.icon(Icons.CHEVRON_RIGHT, Tokens.ICON_MD, ui.colors.onSurfaceVariant))

    fun onClick(listener: View.OnClickListener?): ListItem = apply {
        setOnClickListener(listener)
        isFocusable = true
    }

    override fun setEnabled(enabled: Boolean) {
        super.setEnabled(enabled)
        alpha = if (enabled) 1f else Tokens.DISABLED
        trailingView?.setEnabledWithin(enabled)
        belowViews.forEach { it.setEnabledWithin(enabled) }
    }

    /** Empties the row for another entry, as a recycled row in a [ListScreen]. */
    internal fun reset() {
        icon(null)
        title(null)
        supporting(null)
        trailing(null)
        setOnClickListener(null)
        isClickable = false
        isFocusable = false
        belowViews.forEach(texts::removeView)
        belowViews.clear()
        isEnabled = true
    }

    internal fun setShape(first: Boolean, last: Boolean) {
        if (shape == Shape(first, last)) return
        shape = Shape(first, last)
        val top = (if (first) Tokens.RADIUS_LG else Tokens.RADIUS_SM).toFloat()
        val bottom = (if (last) Tokens.RADIUS_LG else Tokens.RADIUS_SM).toFloat()
        fill =
            ui.shape(ui.colors.surfaceContainer, top, bottom).also {
                background = ui.ripple(it, top, bottom, ui.colors.onSurface)
            }
    }

    internal fun highlight() {
        val fill = checkNotNull(fill) { "A row has its shape once it is in a group" }
        val rest = ui.colors.surfaceContainer
        val tinted = ArgbEvaluator().evaluate(HIGHLIGHT_TINT, rest, ui.colors.primary) as Int
        ValueAnimator.ofArgb(tinted, rest).apply {
            startDelay = HIGHLIGHT_HOLD_MS
            duration = HIGHLIGHT_FADE_MS
            addUpdateListener { fill.setColor(it.animatedValue as Int) }
            fill.setColor(tinted)
            start()
        }
    }
}

private fun View.setEnabledWithin(enabled: Boolean) {
    isEnabled = enabled
    if (this is ViewGroup)
        for (index in 0 until childCount) getChildAt(index).setEnabledWithin(enabled)
}

private const val HIGHLIGHT_TINT = 0.24f
private const val HIGHLIGHT_HOLD_MS = 600L
private const val HIGHLIGHT_FADE_MS = 900L
