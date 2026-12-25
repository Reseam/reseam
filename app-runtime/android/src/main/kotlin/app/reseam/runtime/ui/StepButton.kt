// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime.ui

import android.content.Context
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.widget.ImageView

/**
 * An icon button that runs [step] once per tap, and repeatedly while held. It takes taps only while
 * its row is enabled and [available] is true, such as while a value is short of its limit.
 */
internal class StepButton(context: Context, private val step: () -> Unit) : ImageView(context) {
    private var allowed = true
    private var repeated = false
    private val repeat =
        object : Runnable {
            override fun run() {
                if (!isEnabled) return
                repeated = true
                step()
                postDelayed(this, REPEAT_MS)
            }
        }

    var available = true
        set(value) {
            field = value
            alpha = if (value) 1f else Tokens.DISABLED
            super.setEnabled(allowed && value)
        }

    init {
        setOnClickListener { step() }
    }

    override fun setEnabled(enabled: Boolean) {
        allowed = enabled
        super.setEnabled(enabled && available)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                repeated = false
                postDelayed(repeat, ViewConfiguration.getLongPressTimeout().toLong())
            }
            MotionEvent.ACTION_UP,
            MotionEvent.ACTION_CANCEL -> {
                removeCallbacks(repeat)
                if (repeated) {
                    isPressed = false
                    return true
                }
            }
        }
        return super.onTouchEvent(event)
    }
}

private const val REPEAT_MS = 80L
