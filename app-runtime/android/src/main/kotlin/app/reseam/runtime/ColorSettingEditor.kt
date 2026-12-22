// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.widget.LinearLayout
import app.reseam.runtime.ui.ChoiceRow
import app.reseam.runtime.ui.ListItem
import app.reseam.runtime.ui.Tokens
import app.reseam.runtime.ui.Ui

internal fun SettingRows.color(item: ListItem, color: SchemaSetting.Color) {
    val swatch = ui.colorSwatch(Tokens.ICON_MD)
    item.trailing(swatch)
    onChange(color.key) { swatch.color = settings.getColor(color.key, color.defaultValue) }
    val linked = color.choice
    if (linked == null) item.supporting(summary(color))
    else
        onChange(linked.key) {
            item.supporting(summary(color) ?: chosen(linked).title.resolve(bundle.name))
        }
    item.onClick {
        editColor(ui, bundle, color) { picked, choice ->
            store(color) { settings.setColor(color.key, picked) }
            if (linked != null && choice != null) {
                store(linked) { settings.setString(linked.key, choice) }
            }
        }
    }
}

private fun editColor(
    ui: Ui,
    bundle: ReseamBundle,
    color: SchemaSetting.Color,
    store: (color: Int, choice: String?) -> Unit,
) {
    val settings = bundle.settings
    var choice = color.choice?.let { settings.getChoice(it.key, it.defaultValue) }
    val picker =
        ColorPicker(
            ui,
            settings.getColor(color.key, color.defaultValue),
            color.defaultValue,
            color.opacity,
        )
    val body =
        LinearLayout(ui.context).apply {
            orientation = LinearLayout.VERTICAL
            color.choice?.let { linked ->
                addView(choices(ui, bundle, linked, choice) { picked -> choice = picked })
            }
            addView(picker.view)
        }
    ui.dialog()
        .title(color.title?.resolve(bundle.name))
        .message(color.summary?.resolve(bundle.name))
        .view(body)
        .dismissAction(RuntimeStrings.cancel)
        .action(RuntimeStrings.save) { store(picker.color, choice) }
        .show()
}

private fun choices(
    ui: Ui,
    bundle: ReseamBundle,
    choice: SchemaSetting.Choice,
    chosen: String?,
    onChoose: (String) -> Unit,
): LinearLayout =
    LinearLayout(ui.context).apply {
        orientation = LinearLayout.VERTICAL
        fun build(selected: String?) {
            removeAllViews()
            choice.options.forEach { option ->
                addView(
                    ChoiceRow(ui, option.title.resolve(bundle.name), option.value == selected)
                        .apply {
                            setOnClickListener {
                                onChoose(option.value)
                                build(option.value)
                            }
                        }
                )
            }
        }
        build(chosen)
    }
