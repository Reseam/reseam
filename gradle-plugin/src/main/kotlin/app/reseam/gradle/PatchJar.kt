// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.gradle

import org.gradle.api.Project
import org.gradle.api.artifacts.component.ComponentIdentifier
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.gradle.api.artifacts.component.ProjectComponentIdentifier
import org.gradle.api.artifacts.result.ResolvedComponentResult
import org.gradle.api.artifacts.result.ResolvedDependencyResult
import org.gradle.api.file.DuplicatesStrategy
import org.gradle.api.plugins.JavaPluginExtension
import org.gradle.api.tasks.ClasspathNormalizer
import org.gradle.api.tasks.SourceSet
import org.gradle.api.tasks.TaskProvider
import org.gradle.api.tasks.bundling.Jar
import org.gradle.api.tasks.bundling.ZipEntryCompression
import org.gradle.jvm.toolchain.JavaToolchainService

/** Registers the tasks that build the universal JVM/Android patch jar from [main]. */
internal fun Project.registerPatchJar(main: SourceSet): TaskProvider<Jar> {
    val runtimeClasspath = configurations.getByName("runtimeClasspath").incoming
    val bundled = runtimeClasspath.resolutionResult.rootComponent.map(::bundledComponents)
    val dependencies =
        runtimeClasspath
            .artifactView { componentFilter { it in bundled.get() || isFileDependency(it) } }
            .files
    val compileClasspath = configurations.getByName("compileClasspath").incoming
    val hostRuntime = compileClasspath.artifactView { componentFilter { isHostRuntime(it) } }.files
    val launcher =
        extensions
            .getByType(JavaToolchainService::class.java)
            .launcherFor(extensions.getByType(JavaPluginExtension::class.java).toolchain)
    val classesJar =
        tasks.register("patchClassesJar", Jar::class.java) {
            description = "Bundles the patches with their dependencies."
            archiveFileName.set(reseamArtifact().name.map { "$it-classes.jar" })
            destinationDirectory.set(layout.buildDirectory.dir("reseam"))
            duplicatesStrategy = DuplicatesStrategy.EXCLUDE
            inputs
                .files(hostRuntime)
                .withPropertyName("hostRuntime")
                .withNormalizer(ClasspathNormalizer::class.java)
            from(main.output)
            from(
                provider {
                    dependencies.filter { it.name.endsWith(".jar") }.map(::zipTree)
                }
            )
            exclude(
                PATCH_INDEX,
                "META-INF/*.SF",
                "META-INF/*.DSA",
                "META-INF/*.RSA",
                "META-INF/*.kotlin_module",
            )
            // Dependencies may themselves be fat jars. Match actual host classes
            // rather than packages: kotlin-reflect also lives under kotlin/.
            doFirst { exclude(classPaths(hostRuntime.files)) }
        }
    val optimized =
        tasks.register("optimizePatches", OptimizePatchesTask::class.java) {
            description = "Optimizes the patch classes for the bundle."
            classes.set(classesJar.flatMap { it.archiveFile })
            jdk.set(launcher)
            libraries.from(hostRuntime)
            classpath.from(
                compileClasspath
                    .artifactView { componentFilter { !isHostRuntime(it) } }
                    .files
                    .minus(dependencies)
            )
            output.set(layout.buildDirectory.file("reseam/optimized/classes.jar"))
        }
    val dex =
        tasks.register("patchDex", DexTask::class.java) {
            description = "Dexes the patch jar so it loads on Android."
            sources.from(optimized.flatMap { it.output })
            libraries.from(hostRuntime, provider { AndroidSdk.platformJar() })
            output.set(layout.buildDirectory.dir("reseam/patch-dex"))
        }
    val index =
        tasks.register("patchIndex", PatchIndexTask::class.java) {
            jar.set(classesJar.flatMap { it.archiveFile })
            libraries.from(main.compileClasspath)
            output.set(layout.buildDirectory.file("reseam/index/patches.json"))
        }
    return tasks.register("patchJar", Jar::class.java) {
        group = "build"
        description = "Builds the universal JVM/Android patch jar."
        archiveFileName.set(reseamArtifact().name.map { "$it-patches.jar" })
        destinationDirectory.set(layout.buildDirectory.dir("reseam"))
        entryCompression = ZipEntryCompression.STORED
        from(optimized.flatMap { it.output }.map(::zipTree)) {
            include("**/*.class")
        }
        from(classesJar.map { zipTree(it.archiveFile) }) { exclude("**/*.class") }
        from(dex.map { it.output }) { include("classes*.dex") }
        from(index.flatMap { it.output }) { into("META-INF/reseam") }
    }
}

/**
 * The components [root] reaches without passing through the host runtime. The engine provides the
 * host runtime with everything it depends on, so none of that ships with the patches.
 */
private fun bundledComponents(root: ResolvedComponentResult): Set<ComponentIdentifier> {
    val reached = mutableSetOf<ComponentIdentifier>()
    val pending = ArrayDeque(listOf(root))
    while (pending.isNotEmpty()) {
        val component = pending.removeFirst()
        if (isHostRuntime(component.id) || !reached.add(component.id)) continue
        component.dependencies.filterIsInstance<ResolvedDependencyResult>().mapTo(pending) {
            it.selected
        }
    }
    return reached
}

/** Whether [id] names plain files, as `files("a.jar")` adds, which the graph has no node for. */
private fun isFileDependency(id: ComponentIdentifier): Boolean =
    id !is ModuleComponentIdentifier && id !is ProjectComponentIdentifier

private fun isHostRuntime(id: ComponentIdentifier): Boolean =
    when (id) {
        is ModuleComponentIdentifier ->
            (id.group == "app.reseam" && id.module == "reseam-patch-sdk") ||
                (id.group == "org.jetbrains.kotlin" && id.module.startsWith("kotlin-stdlib"))
        is ProjectComponentIdentifier -> id.projectName == "reseam-patch-sdk"
        else -> false
    }
