// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import app.reseam.runtime.ui.BrandDialog
import app.reseam.runtime.ui.ListItem
import app.reseam.runtime.ui.activity

internal fun SettingRows.choice(item: ListItem, choice: SchemaSetting.Choice) {
    onChange(choice.key) {
        item.supporting(
            if (choice.showValue) chosen(choice).title.resolve(bundle.name) else summary(choice)
        )
    }
    item.onClick {
        ui.dialog()
            .title(choice.title?.resolve(bundle.name))
            .message(summary(choice))
            .choices(dialogOptions(choice), choice.options.indexOf(chosen(choice))) { index ->
                store(choice) { settings.setString(choice.key, choice.options[index].value) }
            }
            .dismissAction(RuntimeStrings.cancel)
            .show()
    }
}

private fun SettingRows.dialogOptions(choice: SchemaSetting.Choice): List<BrandDialog.Option> {
    val withImages = RowCode.OPTION_IMAGE in choice.code
    return choice.options.map { option ->
        BrandDialog.Option(
            option.title.resolve(bundle.name),
            if (withImages) {
                Reseam.settingOptionImage(bundle.name, choice.key, option.value, ui.context)
            } else null,
        )
    }
}

internal fun SettingRows.text(item: ListItem, text: SchemaSetting.Text) {
    if (text.showValue) textSummary(item, text) { value, show -> show(value) }
    else item.supporting(summary(text))
    item.onClick {
        editTextSetting(ui, bundle, text) { value ->
            store(text) { settings.setString(text.key, value) }
        }
    }
}

internal fun SettingRows.folder(item: ListItem, folder: SchemaSetting.Folder) {
    textSummary(item, folder) { value, show -> show(folderName(value)) }
    item.onClick {
        val previous = settings.text(folder)
        pickFolder(activity(ui.context), bundle.name, folder.key) { changed(folder, previous) }
    }
}

internal fun SettingRows.file(item: ListItem, file: SchemaSetting.File) {
    textSummary(item, file) { value, show -> fileName(ui.context, value, show) }
    item.onClick {
        val previous = settings.text(file)
        pickFile(activity(ui.context), bundle.name, file.key, file.mimeTypes) {
            changed(file, previous)
        }
    }
}

private fun SettingRows.textSummary(
    item: ListItem,
    setting: SchemaSetting.Textual,
    display: (value: String, show: (String) -> Unit) -> Unit,
) =
    onChange(setting.key) {
        val value = settings.getString(setting.key, setting.defaultValue)
        if (value.isEmpty()) item.supporting(summary(setting))
        else
            display(value) { shown ->
                if (settings.getString(setting.key, setting.defaultValue) == value) {
                    item.supporting(shown)
                }
            }
    }
