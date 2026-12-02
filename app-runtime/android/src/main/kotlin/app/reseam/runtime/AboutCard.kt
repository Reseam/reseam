// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.runtime

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.TextView
import app.reseam.runtime.ui.Tokens
import app.reseam.runtime.ui.Ui

internal fun aboutCard(ui: Ui, bundle: ReseamBundle): View =
    LinearLayout(ui.context).apply {
        orientation = LinearLayout.VERTICAL
        background = ui.shape(ui.colors.surfaceContainer, Tokens.RADIUS_XL)
        val padding = ui.px(Tokens.SPACE_LG)
        val about = bundle.schema.about
        val bottomPadding =
            if (about != null && about.actions.isNotEmpty()) {
                padding - ui.px(Tokens.BUTTON_INSET)
            } else {
                padding
            }
        setPadding(padding, padding, padding, bottomPadding)
        addView(identity(ui, bundle.schema))
        if (about == null) return@apply
        if (about.links.isNotEmpty()) addView(links(ui, bundle.name, about.links), spaced(ui))
        if (about.actions.isNotEmpty()) {
            addView(actions(ui, bundle.name, about.actions), spaced(ui, Tokens.BUTTON_INSET))
        }
    }

private fun identity(ui: Ui, schema: SettingsSchema): View =
    LinearLayout(ui.context).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        addView(brandRow(ui), LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
        val engine =
            schema.license?.let { RuntimeStrings.engineLicense(schema.engine, it) }
                ?: RuntimeStrings.engine(schema.engine)
        // Version, engine and license share one line.
        val info = listOfNotNull(schema.version?.let(RuntimeStrings::version), engine)
        addView(
            centered(
                ui.text(info.joinToString(" · "), ui.type.bodyMedium, ui.colors.onSurfaceVariant)
            ),
            LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                topMargin = ui.px(Tokens.SPACE_SM)
            },
        )
    }

// Logo on the left, name on the right, the pair centered in the card.
private fun brandRow(ui: Ui): View =
    LinearLayout(ui.context).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        ui.theme.logo?.let {
            addView(
                ui.icon(it, Tokens.LOGO, ui.colors.onSurface),
                LinearLayout.LayoutParams(ui.px(Tokens.LOGO), ui.px(Tokens.LOGO)).apply {
                    marginEnd = ui.px(Tokens.SPACE_MD)
                },
            )
        }
        addView(
            ui.text(ui.theme.brand.name, ui.type.titleLarge, ui.colors.onSurface).apply {
                setTextSize(TypedValue.COMPLEX_UNIT_SP, Tokens.BRAND_NAME_SP)
                includeFontPadding = false
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
            }
        )
    }

private fun <T : TextView> centered(view: T): T = view.apply {
    gravity = Gravity.CENTER_HORIZONTAL
    textAlignment = View.TEXT_ALIGNMENT_CENTER
}

private fun links(ui: Ui, bundle: String, links: List<SettingsSchema.Link>): View =
    LinearLayout(ui.context).apply {
        gravity = Gravity.CENTER_HORIZONTAL
        links.forEach { link ->
            addView(
                ui.iconButton(link.icon, ui.colors.onSurfaceVariant, link.label.resolve(bundle)) {
                    open(it, link.url)
                }
            )
        }
    }

private fun actions(ui: Ui, bundle: String, actions: List<SettingsSchema.Link>): View =
    ui.buttonRow(
        actions.map { action ->
            ui.tonalButton(action.label.resolve(bundle), action.icon) { open(it, action.url) }
        }
    )

private fun spaced(ui: Ui, trim: Int = 0) =
    LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT,
        )
        .apply { topMargin = ui.px(Tokens.SPACE_SM - trim) }

private fun open(view: View, url: String) {
    if (url.isBlank()) return
    try {
        view.context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    } catch (_: ActivityNotFoundException) {}
}
