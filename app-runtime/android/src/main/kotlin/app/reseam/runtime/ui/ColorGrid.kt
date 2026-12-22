// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.Rect
import android.view.View
import android.view.ViewOutlineProvider
import android.widget.LinearLayout
import app.reseam.runtime.ColorCode

/** Opaque colors to pick with a tap: a row of grays over the shades of each hue, dark to light. */
internal class ColorGrid(ui: Ui, onPick: (color: Int) -> Unit) : LinearLayout(ui.context) {
    private val cells = ROWS.map { row ->
        row.map { color -> Cell(ui, color).apply { setOnClickListener { onPick(color) } } }
    }

    init {
        orientation = VERTICAL
        cells.forEach { row ->
            addView(
                LinearLayout(context).apply {
                    row.forEach { addView(it, LayoutParams(0, LayoutParams.MATCH_PARENT, 1f)) }
                },
                LayoutParams(LayoutParams.MATCH_PARENT, ui.px(CELL_HEIGHT)),
            )
        }
        val radius = ui.px(Tokens.RADIUS_SM).toFloat()
        outlineProvider =
            object : ViewOutlineProvider() {
                override fun getOutline(view: View, outline: Outline) =
                    outline.setRoundRect(0, 0, view.width, view.height, radius)
            }
        clipToOutline = true
    }

    /** Marks the cell of the opaque [color], if the grid has it. */
    fun select(color: Int) = cells.flatten().forEach { it.isSelected = it.color == color }

    private class Cell(ui: Ui, val color: Int) : View(ui.context) {
        private val stroke = ui.px(RING).toFloat()
        private val ring =
            Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = stroke
                this.color =
                    if (Color.luminance(this@Cell.color) > 0.5f) Color.BLACK else Color.WHITE
            }

        init {
            setBackgroundColor(color)
            isFocusable = true
            contentDescription = ColorCode.format(color, opacity = false)
        }

        override fun onFocusChanged(gained: Boolean, direction: Int, previous: Rect?) {
            super.onFocusChanged(gained, direction, previous)
            invalidate()
        }

        override fun onDraw(canvas: Canvas) {
            if (!isSelected && !isFocused) return
            canvas.drawRect(stroke / 2, stroke / 2, width - stroke / 2, height - stroke / 2, ring)
        }
    }
}

private const val CELL_HEIGHT = 28
private const val RING = 3

// Spaced by how different they look, which even steps around the color wheel are not.
private val HUES = listOf(0f, 20f, 38f, 52f, 85f, 140f, 180f, 210f, 250f, 310f)
private val SHADES =
    listOf(1f to 0.3f, 1f to 0.5f, 1f to 0.75f, 1f to 1f, 0.75f to 1f, 0.5f to 1f, 0.25f to 1f)
private val GRAYS = HUES.indices.map { 1f - it / (HUES.size - 1f) }

private val ROWS: List<List<Int>> =
    listOf(GRAYS.map { hsv(0f, 0f, it) }) +
        SHADES.map { (saturation, brightness) -> HUES.map { hsv(it, saturation, brightness) } }

private fun hsv(hue: Float, saturation: Float, brightness: Float): Int =
    Color.HSVToColor(floatArrayOf(hue, saturation, brightness))
