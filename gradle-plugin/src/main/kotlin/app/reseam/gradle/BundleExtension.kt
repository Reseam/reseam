// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.gradle

import org.gradle.api.file.ConfigurableFileCollection

/** What the root project ships in the bundle besides its modules. */
abstract class ReseamBundleExtension {
    /**
     * The files under `resources/` in the bundle, which patches copy into apps: the project's
     * `resources/` folder, and what is added with `from`. A folder, or a task's output folder,
     * ships its contents, so a file the build makes ships without being committed.
     */
    abstract val resources: ConfigurableFileCollection
}
