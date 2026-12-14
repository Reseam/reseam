// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.app.Activity
import android.app.Application
import android.content.ComponentCallbacks
import android.content.res.Configuration
import android.os.Bundle
import android.util.Log
import android.view.ViewGroup
import android.widget.FrameLayout
import app.reseam.runtime.ui.Theme
import app.reseam.runtime.ui.fullScreenDialog
import java.lang.ref.WeakReference

/**
 * A full-screen dialog works with the installed manifest even when patches are mounted over an app.
 */
internal class SettingsPanel : Application.ActivityLifecycleCallbacks, ComponentCallbacks {
    private var resumed = WeakReference<Activity>(null)
    private var state: PanelState = PanelState.Hidden()
    private val visible: PanelState.Visible
        get() = checkNotNull(state as? PanelState.Visible) { "Settings are not open" }

    private fun push(pageId: String) {
        val current = visible.session
        current.pages.add(OpenPage(pageId))
        current.display(SettingsSession.Direction.FORWARD)
    }

    private fun back() {
        val current = visible.session
        if (current.pages.size == 1) {
            current.dialog.dismiss()
            return
        }
        current.pages.removeAt(current.pages.lastIndex)
        current.display(SettingsSession.Direction.BACKWARD)
    }

    fun show(
        bundle: ReseamBundle,
        pages: List<OpenPage>,
        opened: RestartState? = state.restore?.opened,
    ) {
        if (state is PanelState.Visible) return
        val activity = resumed.get()
        if (activity == null) {
            Log.e(LOG_TAG, "Cannot open settings: no screen of the app is in the foreground")
            return
        }
        val before = opened ?: bundle.restartState()
        val dialog = fullScreenDialog(activity, ::back, ::closed)
        val frame = FrameLayout(dialog.context)
        dialog.setContentView(frame)
        checkNotNull(dialog.window) { "A dialog always owns a window" }
            .setLayout(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        val current = SettingsSession(bundle, activity, dialog, frame, ::back, ::push)
        state =
            PanelState.Visible(
                current,
                before,
                state.restore?.copy(bundle = bundle, opened = before),
            )
        current.pages.addAll(pages)
        current.theme()
        dialog.show()
    }

    private fun closed() {
        val current = visible
        current.session.release()
        state = PanelState.Hidden(current.restore?.copy(opened = null))
        reportSettings(current.session.host.applicationContext)
        offerRestart(current.session.host, current.session.bundle, current.opened)
    }

    override fun onConfigurationChanged(configuration: Configuration) {
        val current = (state as? PanelState.Visible)?.session ?: return
        val darkChanged =
            current.ui.theme.dark != Theme.of(current.bundle.brand, current.dialog.context).dark
        if (darkChanged || current.locales != Reseam.locales) {
            current.theme()
        }
    }

    override fun onLowMemory() {}

    override fun onActivityResumed(activity: Activity) {
        resumed = WeakReference(activity)
        val showing = state as? PanelState.Visible
        // Some apps handle a configuration change by finishing the host and starting it again.
        if (showing != null && showing.session.host.replacedBy(activity)) {
            setAside(showing, showing.reopening())
        }
        val restore = state.restore ?: return
        if (activity.javaClass != restore.host) return
        state = (state as? PanelState.Visible)?.copy(restore = null) ?: PanelState.Hidden()
        show(restore.bundle, restore.pages, restore.opened)
    }

    override fun onActivityDestroyed(activity: Activity) {
        val showing = state as? PanelState.Visible ?: return
        if (activity !== showing.session.host) return
        setAside(
            showing,
            if (activity.isChangingConfigurations) showing.reopening()
            else showing.restore?.copy(opened = null),
        )
    }

    private fun setAside(showing: PanelState.Visible, restore: PanelRestore?) {
        val current = showing.session
        // Dismiss listeners run later, after a recreated host has already resumed.
        current.dialog.setOnDismissListener(null)
        current.dialog.dismiss()
        current.release()
        state = PanelState.Hidden(restore)
    }

    private fun PanelState.Visible.reopening() =
        PanelRestore(session.bundle, opened, session.openPages(), session.host.javaClass)

    private fun Activity.replacedBy(next: Activity) = isFinishing && next.javaClass == javaClass

    override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) {}

    override fun onActivityStarted(activity: Activity) {}

    override fun onActivityPaused(activity: Activity) {}

    override fun onActivityStopped(activity: Activity) {}

    override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) {}
}
