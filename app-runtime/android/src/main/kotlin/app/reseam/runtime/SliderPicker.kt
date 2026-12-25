// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.os.Build
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import app.reseam.runtime.ui.Icons
import app.reseam.runtime.ui.Tokens
import app.reseam.runtime.ui.Ui

/**
 * A slider with the labels of its ends over it and its value under it, between step buttons when it
 * picks one value.
 */
internal class SliderPicker(
    ui: Ui,
    private val bundle: String,
    private val scale: SliderScale,
    thumbs: Int,
    private val onChange: (values: List<Double>, settled: Boolean) -> Unit,
) {
    private val slider = ui.slider(scale.steps, thumbs)
    private val shown =
        ui.text("", ui.type.labelLarge, ui.colors.onSurface).apply {
            gravity = Gravity.CENTER_HORIZONTAL
        }
    private val stepButtons =
        if (thumbs == 1) {
            ui.stepButton(Icons.MINUS, RuntimeStrings.decrease) { step(-1) } to
                ui.stepButton(Icons.PLUS, RuntimeStrings.increase) { step(1) }
        } else null
    val view =
        LinearLayout(ui.context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, ui.px(Tokens.SPACE_SM), 0, 0)
            addView(
                LinearLayout(ui.context).apply {
                    addView(end(ui, scale.valueAt(0)))
                    addView(View(ui.context), LinearLayout.LayoutParams(0, 0, 1f))
                    addView(end(ui, scale.valueAt(scale.steps)))
                }
            )
            addView(slider)
            addView(
                stepButtons?.let { (decrease, increase) ->
                    LinearLayout(ui.context).apply {
                        gravity = Gravity.CENTER_VERTICAL
                        addView(decrease)
                        addView(shown, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                        addView(increase)
                    }
                } ?: shown
            )
        }

    init {
        slider.setOnChangeListener { view, _, settled ->
            changed(view.positions.map(scale::valueAt), settled)
        }
    }

    fun set(values: List<Double>) {
        slider.setPosition(*values.map(scale::positionOf).toIntArray())
        show(values)
    }

    private fun changed(values: List<Double>, settled: Boolean) {
        show(values)
        onChange(values, settled)
    }

    /**
     * A logarithmic scale rounds several positions to one value, so this skips to a different one.
     */
    private fun step(direction: Int) {
        val from = slider.positions.single()
        val value = scale.valueAt(from)
        val to =
            generateSequence(from + direction) { it + direction }
                .takeWhile { it in 0..scale.steps }
                .firstOrNull { scale.valueAt(it) != value } ?: return
        slider.setPosition(to)
        changed(listOf(scale.valueAt(to)), settled = true)
    }

    private fun end(ui: Ui, value: Double) =
        ui.text(scale.label(value, bundle), ui.type.labelMedium, ui.colors.onSurfaceVariant)

    private fun show(values: List<Double>) {
        shown.text = values.joinToString(" – ") { scale.label(it, bundle) }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) slider.stateDescription = shown.text
        stepButtons?.let { (decrease, increase) ->
            val position = slider.positions.single()
            decrease.available = position > 0
            increase.available = position < scale.steps
        }
    }
}
