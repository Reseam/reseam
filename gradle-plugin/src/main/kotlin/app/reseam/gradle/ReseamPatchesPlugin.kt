// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.gradle

import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.tasks.SourceSetContainer

internal class ReseamPatchesPlugin : Plugin<Project> {
    override fun apply(project: Project) {
        project.reseamArtifact()
        // Only Kotlin calls patch code, so the checks would never fire.
        project.applyKotlinWithoutNullChecks()
        project.dependencies.add("compileOnly", "app.reseam:reseam-patch-sdk:$reseamVersion")

        val reseam = project.extensions.create("reseam", ReseamPatchesExtension::class.java)
        val refs =
            project.tasks.register("generatePatchRefs", GeneratePatchRefsTask::class.java) {
                description =
                    "Generates references to the patches of the bundles this module depends on."
                published.set(project.provider { reseam.published })
                local.from(project.provider { reseam.local })
                reseamBinary.set(
                    project.layout.file(
                        project.provider {
                            if (reseam.published.isEmpty() && reseam.local.isEmpty()) null
                            else project.reseamExecutable().get()
                        }
                    )
                )
                cache.set(project.layout.buildDirectory.dir("reseam/bundles"))
                output.set(project.layout.buildDirectory.dir("generated/reseam/refs"))
            }
        val extensions = project.resolve(ModuleVariant.EXPORTS)
        val bindings =
            project.tasks.register("generateExtensionBindings", ExportBindingsTask::class.java) {
                description =
                    "Generates bindings to the @Export declarations of this module's extensions."
                classes.from(extensions)
                output.set(project.layout.buildDirectory.dir("generated/reseam/bindings"))
            }
        val javascript = project.resolve(ModuleVariant.JAVASCRIPT)
        val javascriptBindings =
            project.tasks.register(
                "generateJavascriptBindings",
                JavascriptBindingsTask::class.java,
            ) {
                description =
                    "Generates bindings to the exports of this module's JavaScript extensions."
                exports.from(javascript)
                packageName.set(
                    project.reseamArtifact().name.map {
                        "app.reseam.${it.replace('-', '_')}.bindings"
                    }
                )
                output.set(project.layout.buildDirectory.dir("generated/reseam/javascript"))
            }
        project.kotlinSourceSet("main").kotlin.apply {
            srcDir(refs)
            srcDir(bindings.flatMap { it.output })
            srcDir(javascriptBindings.flatMap { it.output })
        }

        val main = project.extensions.getByType(SourceSetContainer::class.java).getByName("main")
        project.reseamStrings()?.let { strings ->
            val tables = project.registerStringTables(strings)
            project.kotlinSourceSet("main").kotlin.srcDir(tables.flatMap { it.host })
            main.resources.srcDir(tables.flatMap { it.json })
        }
        val patchJar = project.registerPatchJar(main)
        project.tasks.named("build") { dependsOn(patchJar) }
    }
}
