// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.graphics.Color
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import app.reseam.runtime.ui.ColorGrid
import app.reseam.runtime.ui.Icons
import app.reseam.runtime.ui.OpacitySlider
import app.reseam.runtime.ui.Tokens
import app.reseam.runtime.ui.Ui
import app.reseam.runtime.ui.afterTextChanged
import java.text.NumberFormat

/** Picks a color from a grid and its opacity from a strip, or both from the color's code. */
internal class ColorPicker(
    private val ui: Ui,
    initial: Int,
    private val default: Int,
    private val opacity: Boolean,
) {
    var color = initial
        private set

    private val grid = ColorGrid(ui) { show(it and RGB or (color and RGB.inv())) }
    private val strip =
        OpacitySlider(ui).apply {
            contentDescription = RuntimeStrings.colorOpacity
            setOnChangeListener { _, alpha, _ -> show(color and RGB or (alpha shl ALPHA_SHIFT)) }
        }
    private val percentage =
        ui.text("", ui.type.labelLarge, ui.colors.onSurface).apply { gravity = Gravity.END }
    private val preview = ui.colorSwatch(PREVIEW)
    private val code = ui.textField(RuntimeStrings.colorCode)

    val view =
        LinearLayout(ui.context).apply {
            orientation = LinearLayout.VERTICAL
            addView(grid)
            if (opacity) {
                addView(
                    ui.text(
                            RuntimeStrings.colorOpacity,
                            ui.type.labelMedium,
                            ui.colors.onSurfaceVariant,
                        )
                        .apply { setPadding(0, ui.px(Tokens.SPACE_LG), 0, 0) }
                )
                addView(
                    row().apply {
                        addView(strip, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                        addView(
                            percentage,
                            LinearLayout.LayoutParams(ui.px(PERCENTAGE_WIDTH), WRAP_CONTENT),
                        )
                    }
                )
            }
            addView(
                row().apply {
                    setPadding(0, ui.px(Tokens.SPACE_LG), 0, 0)
                    addView(
                        preview,
                        LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                            marginEnd = ui.px(Tokens.SPACE_LG)
                        },
                    )
                    addView(code, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                }
            )
        }

    init {
        code.action(Icons.RESET, RuntimeStrings.restoreDefault) { show(default) }
        show(initial)
        // A code still being typed leaves the color as it was.
        code.field.afterTextChanged { typed ->
            ColorCode.parse(typed)
                ?.let { if (opacity) it else it or RGB.inv() }
                ?.takeIf { it != color }
                ?.let { show(it, typed = true) }
        }
    }

    private fun row() = LinearLayout(ui.context).apply { gravity = Gravity.CENTER_VERTICAL }

    private fun show(picked: Int, typed: Boolean = false) {
        color = picked
        val alpha = Color.alpha(picked)
        grid.select(picked or RGB.inv())
        strip.color = picked or RGB.inv()
        strip.setPosition(alpha)
        percentage.text = NumberFormat.getPercentInstance().format(alpha / OPAQUE)
        preview.color = picked
        if (!typed) code.text(ColorCode.format(picked, opacity))
        code.showAction(picked != default)
    }
}

private const val RGB = 0xFFFFFF
private const val ALPHA_SHIFT = 24
private const val OPAQUE = 255.0
private const val PREVIEW = 48
private const val PERCENTAGE_WIDTH = 56
