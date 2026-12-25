// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.view.View
import app.reseam.runtime.ui.ListItem
import app.reseam.runtime.ui.Ui
import app.reseam.runtime.ui.activity
import app.reseam.runtime.ui.show

/** Keeps rows on pages and in search synchronized with values changed in either place. */
internal class SettingRows(val bundle: ReseamBundle, val ui: Ui) : Settings.OnChangeListener {
    private val refreshes = mutableMapOf<String, MutableList<() -> Unit>>()

    // Rows whose state patch code computes may depend on any setting.
    private val everyChange = mutableListOf<() -> Unit>()
    val settings = bundle.settings
    private val refreshComputed = { everyChange.forEach { it() } }

    fun follow(screen: View) {
        screen.addOnAttachStateChangeListener(
            object : View.OnAttachStateChangeListener {
                override fun onViewAttachedToWindow(v: View) {
                    settings.addOnChangeListener(this@SettingRows)
                    bundle.screens.add(refreshComputed)
                }

                override fun onViewDetachedFromWindow(v: View) {
                    settings.removeOnChangeListener(this@SettingRows)
                    bundle.screens.remove(refreshComputed)
                }
            }
        )
    }

    override fun onChanged(key: String?) {
        refreshes[key]?.forEach { it() }
        everyChange.forEach { it() }
    }

    fun create(setting: SchemaSetting): ListItem {
        val item = ui.listItem(setting.title?.resolve(bundle.name)).icon(setting.icon)
        when (setting) {
            is SchemaSetting.Toggle -> toggle(item, setting)
            is SchemaSetting.Choice -> choice(item, setting)
            is SchemaSetting.Folder -> folder(item, setting)
            is SchemaSetting.File -> file(item, setting)
            is SchemaSetting.Text -> text(item, setting)
            is SchemaSetting.Number -> number(item, setting)
            is SchemaSetting.Range -> range(item, setting)
            is SchemaSetting.Color -> color(item, setting)
            is SchemaSetting.Action -> action(item, setting)
            is SchemaSetting.Note -> item.supporting(summary(setting))
        }
        if (RowCode.VIEW in setting.code) {
            Reseam.settingView(bundle.name, setting.key, ui.context)?.let { view ->
                item.below(view)
                onAnyChange { view.invalidate() }
            }
        }
        if (RowCode.SUMMARY in setting.code) {
            onAnyChange {
                Reseam.settingSummary(bundle.name, setting.key, settings.text(setting), ui.context)
                    ?.let(item::supporting)
            }
        }
        val coverers =
            if (setting is SchemaSetting.Toggle) settings.coverers(setting.key) else emptyList()
        setting.follow(listOfNotNull(setting.enabledBy) + coverers, RowCode.ENABLED) {
            item.isEnabled = editable(setting)
        }
        setting.follow(listOfNotNull(setting.shownBy), RowCode.SHOWN) {
            item.show(shown(setting))
        }
        return item
    }

    fun onChange(key: String, refresh: () -> Unit) {
        refresh()
        refreshes.getOrPut(key) { mutableListOf() }.add(refresh)
    }

    private fun onAnyChange(refresh: () -> Unit) {
        refresh()
        everyChange.add(refresh)
    }

    /**
     * Runs [refresh] now, after [toggles] change, and after every change when the patch gives
     * [code].
     */
    private fun SchemaSetting.follow(toggles: List<String>, code: RowCode, refresh: () -> Unit) {
        toggles.forEach { onChange(it, refresh) }
        if (code in this.code) onAnyChange(refresh) else refresh()
    }

    /**
     * Whether [toggle] is on, when there is one, and the patch's [code] agrees, when it has any.
     */
    private fun SchemaSetting.allows(toggle: String?, code: RowCode, decide: () -> Boolean) =
        toggle?.let { settings.getBoolean(it, false) } != false && (code !in this.code || decide())

    private fun editable(setting: SchemaSetting): Boolean =
        !(setting is SchemaSetting.Toggle && settings.isCovered(setting.key)) &&
            setting.allows(setting.enabledBy, RowCode.ENABLED) {
                Reseam.settingEnabled(bundle.name, setting.key, ui.context)
            }

    private fun shown(setting: SchemaSetting): Boolean =
        setting.allows(setting.shownBy, RowCode.SHOWN) {
            Reseam.settingShown(bundle.name, setting.key, ui.context)
        }

    fun store(setting: SchemaSetting, store: () -> Unit) {
        val previous = settings.text(setting)
        store()
        changed(setting, previous)
    }

    fun changed(setting: SchemaSetting, previous: String) {
        if (RowCode.CHANGE in setting.code && settings.text(setting) != previous) {
            Reseam.settingChanged(bundle.name, setting.key, previous, activity(ui.context))
        }
    }

    fun summary(setting: SchemaSetting): CharSequence? = setting.summary?.resolve(bundle.name)

    fun chosen(choice: SchemaSetting.Choice): SchemaSetting.Choice.Option =
        choice.options[choice.index(settings.getString(choice.key, choice.defaultValue))]

    private fun toggle(item: ListItem, toggle: SchemaSetting.Toggle) {
        val view = ui.switchView()
        view.setOnCheckedChangeListener { _, checked ->
            store(toggle) { settings.setBoolean(toggle.key, checked) }
        }
        item.trailing(view).onClick { view.toggle() }
        val showValue: () -> Unit = {
            val on = settings.getBoolean(toggle.key, toggle.defaultValue)
            view.setChecked(on)
            item.supporting(toggle.summary(on)?.resolve(bundle.name))
        }
        (listOf(toggle.key) + settings.coverers(toggle.key)).forEach { onChange(it, showValue) }
    }

    private fun action(item: ListItem, action: SchemaSetting.Action) {
        item.supporting(summary(action)).onClick {
            Reseam.runAction(bundle.name, action.key, activity(ui.context))
        }
    }
}
