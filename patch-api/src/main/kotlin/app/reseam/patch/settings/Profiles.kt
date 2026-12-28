// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.patch.settings

/**
 * Starting values for a bundle's settings, which users pick while patching. An app patched with a
 * profile starts with its values in place of the settings' own defaults, and users change them in
 * the app as before. [key] names the profile in a selection.
 */
class Profile
internal constructor(
    val key: String,
    val title: StringRef,
    val description: StringRef,
    private val starting: (Setting<*>) -> Setting<*>,
) {
    /** [contributions] with each setting as the app starts it under this profile. */
    internal fun start(contributions: List<SettingsContribution>): List<SettingsContribution> =
        contributions.map {
            when (it) {
                is SettingsSection -> it.copy(settings = it.settings.map(::start))
                is StoredSettings -> StoredSettings(it.settings.map(::start))
            }
        }

    private fun start(setting: Setting<*>): Setting<*> {
        val started = starting(setting)
        val choice = (started as? ColorSetting)?.choice ?: return started
        return started.copy(choice = start(choice) as ChoiceSetting)
    }

    internal companion object {
        /** Every host offers it: each toggle starts on, so every patch of a run is active. */
        val EVERYTHING_ON =
            Profile(
                "everything_on",
                RuntimeStrings.everythingOn,
                RuntimeStrings.everythingOnSummary,
            ) {
                (it as? ToggleSetting)?.startingAt(true) ?: it
            }
    }
}

/** A profile's starting values, one per line: `AppSettings.hideAds startsAs true`. */
class ProfileBuilder internal constructor() {
    private val starts = mutableMapOf<String, (Setting<*>) -> Setting<*>>()

    /** Starts this setting at [value] in an app patched with the profile. */
    infix fun <T> Setting<T>.startsAs(value: T) {
        require(kind.runtimeValue != null) { "$key holds no value for a profile to start" }
        require(key !in starts) { "The profile starts $key twice" }
        // Fails while the bundle builds for a value the setting does not take.
        startingAt(value)
        // A run's copy of the setting has its key, and so its value type.
        @Suppress("UNCHECKED_CAST")
        starts[key] = {
            (it as Setting<T>).startingAt(value)
        }
    }

    internal fun build(key: String, title: StringRef, description: StringRef): Profile {
        val starts = starts.toMap()
        return Profile(key, title, description) { starts[it.key]?.invoke(it) ?: it }
    }
}
