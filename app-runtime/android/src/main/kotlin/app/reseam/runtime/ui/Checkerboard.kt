// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Shader

/** Paints the checkerboard that see-through colors are shown over. */
internal fun checkerboardPaint(ui: Ui): Paint {
    val tile =
        Bitmap.createBitmap(
            intArrayOf(Color.WHITE, Color.LTGRAY, Color.LTGRAY, Color.WHITE),
            2,
            2,
            Bitmap.Config.ARGB_8888,
        )
    val square = ui.px(Tokens.SPACE_XS).toFloat()
    return Paint(Paint.ANTI_ALIAS_FLAG).apply {
        isFilterBitmap = false
        shader =
            BitmapShader(tile, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT).apply {
                setLocalMatrix(Matrix().apply { setScale(square, square) })
            }
    }
}
