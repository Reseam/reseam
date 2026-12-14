// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.app.Activity
import android.app.Dialog
import android.os.LocaleList
import android.widget.FrameLayout
import app.reseam.runtime.ui.Motion
import app.reseam.runtime.ui.Ui
import app.reseam.runtime.ui.paintSurface

internal class SettingsSession(
    val bundle: ReseamBundle,
    val host: Activity,
    val dialog: Dialog,
    private val frame: FrameLayout,
    private val back: () -> Unit,
    private val open: (OpenPage) -> Unit,
) {
    lateinit var ui: Ui
        private set

    var locales: LocaleList = Reseam.locales
        private set

    val pages = mutableListOf<OpenPage>()
    private var shown: Shown? = null
    private var transition: Animator? = null

    /** The page on screen and the stack entry it shows. */
    private class Shown(val entry: OpenPage, val page: BuiltPage) {
        fun keepScroll() {
            entry.scrollY = page.scroll.scrollY
        }
    }

    enum class Direction {
        NONE,
        FORWARD,
        BACKWARD,
    }

    fun display(direction: Direction) {
        transition?.end()
        val previous = shown?.page?.view
        shown?.keepScroll()
        val entry = pages.last()
        val next =
            settingsPage(bundle, ui, entry, back, open, ::toggleTheme, ::setLanguage) {
                restart(host)
            }
        if (entry.scrollY != 0) next.scroll.onceLaidOut { scrollTo(0, entry.scrollY) }
        entry.takeReveal()?.let(next::reveal)
        shown = Shown(entry, next)
        frame.addView(next.view)
        // Insets reach only views attached when the window first lays out.
        frame.requestApplyInsets()
        if (previous == null) return
        if (direction == Direction.NONE) {
            frame.removeView(previous)
            return
        }
        val animation = Motion.sharedAxisX(previous, next.view, direction == Direction.FORWARD)
        transition = animation
        animation.apply {
            addListener(
                object : AnimatorListenerAdapter() {
                    override fun onAnimationEnd(animation: Animator) {
                        frame.removeView(previous)
                        transition = null
                    }
                }
            )
            start()
        }
    }

    fun theme() {
        ui = bundle.ui(dialog.context)
        locales = Reseam.locales
        checkNotNull(dialog.window) { "A dialog always owns a window" }.paintSurface(ui)
        display(Direction.NONE)
    }

    private fun toggleTheme() {
        Appearance.toggle(dialog.context)
        theme()
    }

    private fun setLanguage(tag: String?) {
        Appearance.language = tag
        theme()
    }

    /** The open pages, with the one on screen scrolled where it is now. */
    fun openPages(): List<OpenPage> {
        shown?.keepScroll()
        return pages.map { OpenPage(it.id, it.scrollY, it.query) }
    }

    fun release() {
        transition?.end()
        shown = null
        pages.clear()
    }
}

/**
 * A page on the settings stack: how far it was scrolled and what was searched on it when it was
 * last on screen, and the setting whose row to reveal the first time it shows.
 */
internal class OpenPage(
    val id: String,
    var scrollY: Int = 0,
    var query: String = "",
    private var reveal: String? = null,
) {
    fun takeReveal(): String? = reveal.also { reveal = null }
}
