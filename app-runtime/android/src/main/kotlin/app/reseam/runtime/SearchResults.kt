// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import app.reseam.runtime.ui.Icons
import app.reseam.runtime.ui.ListItem
import app.reseam.runtime.ui.Tokens
import app.reseam.runtime.ui.Ui
import app.reseam.runtime.ui.VectorIcon
import java.util.Locale

internal class SearchResults(
    private val ui: Ui,
    private val bundle: ReseamBundle,
    private val rows: SettingRows,
    private val page: View,
    private val open: (section: SettingsSchema.Section, key: String) -> Unit,
) {
    val view: LinearLayout =
        LinearLayout(ui.context).apply {
            orientation = LinearLayout.VERTICAL
            visibility = View.GONE
        }
    private val empty = settingsMessage(ui, RuntimeStrings.noSearchResults)
    private val items = mutableMapOf<String, ListItem>()

    fun show(query: String) {
        val normalized = query.trim().lowercase(Locale.ROOT)
        val words = if (normalized.isEmpty()) emptyList() else normalized.split(WHITESPACE)
        val searching = words.isNotEmpty()
        page.visibility = if (searching) View.GONE else View.VISIBLE
        view.visibility = if (searching) View.VISIBLE else View.GONE
        view.removeAllViews()
        if (!searching) return
        for (section in bundle.schema.sections) {
            val matches = section.settings.filter { matches(it, words) }
            if (matches.isEmpty()) continue
            val label = label(section)
            val group =
                ui.itemGroup()
                    .label(label, openButton(label) { open(section, matches.first().key) })
            view.addView(group)
            matches.forEach { setting ->
                val item = items.getOrPut(setting.key) { rows.create(setting) }
                // Reused items still belong to the previous query's group.
                (item.parent as? ViewGroup)?.removeView(item)
                group.add(item)
            }
        }
        if ((0 until view.childCount).none { view.getChildAt(it).visibility == View.VISIBLE }) {
            view.addView(empty)
        }
    }

    private fun openButton(label: String, onClick: View.OnClickListener): TextView =
        ui.button(RuntimeStrings.open, onClick).apply {
            contentDescription = RuntimeStrings.openSection(label)
            setCompoundDrawablesRelativeWithIntrinsicBounds(
                null,
                null,
                VectorIcon(Icons.CHEVRON_RIGHT, ui.px(Tokens.ICON_SM), ui.colors.primary),
                null,
            )
            compoundDrawablePadding = ui.px(Tokens.SPACE_XS)
            setPaddingRelative(ui.px(Tokens.SPACE_MD), 0, ui.px(Tokens.SPACE_SM), 0)
        }

    private fun label(section: SettingsSchema.Section): String {
        val path = bundle.schema.path(section.page, bundle.name).ifEmpty { null }
        val title = section.title?.resolve(bundle.name)
        return listOfNotNull(path, title).joinToString(" › ")
    }

    private fun matches(setting: SchemaSetting, words: List<String>): Boolean {
        val text =
            (listOfNotNull(setting.title, setting.summary) +
                    if (setting is SchemaSetting.Toggle) {
                        listOfNotNull(setting.summaryOn, setting.summaryOff)
                    } else {
                        emptyList()
                    })
                .joinToString("\n") { it.resolve(bundle.name) }
                .lowercase(Locale.ROOT)
        return words.all { it in text }
    }
}

private val WHITESPACE = Regex("\\s+")
