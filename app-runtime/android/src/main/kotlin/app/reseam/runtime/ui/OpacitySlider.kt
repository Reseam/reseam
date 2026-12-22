// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader

/** A slider over the alpha values of [color], whose track shows each of them. */
internal class OpacitySlider(ui: Ui) : SliderView(ui, OPAQUE, 1) {
    private val radius = ui.px(TRACK_RADIUS).toFloat()
    private val ring = ui.px(RING).toFloat()
    private val checkerboard = checkerboardPaint(ui)
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)

    override val endInset: Float
        get() = radius

    /** An opaque color. */
    var color = Color.BLACK
        set(value) {
            field = value
            invalidate()
        }

    override fun onDraw(canvas: Canvas) {
        val center = height / 2f
        val left = trackStart - radius
        val right = trackEnd + radius
        val transparent = color and RGB
        canvas.drawRoundRect(
            left,
            center - radius,
            right,
            center + radius,
            radius,
            radius,
            checkerboard,
        )
        paint.style = Paint.Style.FILL
        paint.color = Color.BLACK
        paint.shader =
            LinearGradient(xOf(0), 0f, xOf(OPAQUE), 0f, transparent, color, Shader.TileMode.CLAMP)
        canvas.drawRoundRect(left, center - radius, right, center + radius, radius, radius, paint)
        paint.shader = null
        paint.style = Paint.Style.STROKE
        val x = xOf(positions.single())
        paint.color = Colors.withOpacity(Color.BLACK, Tokens.SCRIM)
        paint.strokeWidth = ring * 2
        canvas.drawCircle(x, center, radius - ring * 1.5f, paint)
        paint.color = Color.WHITE
        paint.strokeWidth = ring
        canvas.drawCircle(x, center, radius - ring * 1.5f, paint)
    }
}

private const val OPAQUE = 255
private const val RGB = 0xFFFFFF
private const val TRACK_RADIUS = 14
private const val RING = 3
