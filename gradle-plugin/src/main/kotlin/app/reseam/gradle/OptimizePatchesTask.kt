// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.gradle

import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.FileCollection
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Classpath
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.Nested
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.TaskAction
import org.gradle.jvm.toolchain.JavaLauncher
import org.gradle.process.ExecOperations

/**
 * The patch classes as the bundle ships them. R8 optimizes them and drops what only compilers and
 * debuggers read, keeping line numbers for stack traces. Public classes and members keep their
 * names, so the engine and the modules that use this one find what they refer to.
 */
internal abstract class OptimizePatchesTask @Inject constructor(private val exec: ExecOperations) :
    DefaultTask() {
    @get:Classpath val compiler: FileCollection = project.d8Classpath()

    @get:InputFile abstract val classes: RegularFileProperty

    /** The JDK the patches compile against, whose classes R8 reads as a library. */
    @get:Nested abstract val jdk: Property<JavaLauncher>

    @get:Classpath abstract val libraries: ConfigurableFileCollection

    /** Classes the patches refer to that ship elsewhere: the bundle's other modules. */
    @get:Classpath abstract val classpath: ConfigurableFileCollection

    @get:OutputFile abstract val output: RegularFileProperty

    @TaskAction
    fun run() {
        val work = temporaryDir.also(::recreate)
        val rules = work.resolve("rules.pro").apply { writeText(RULES) }
        exec.r8(
            compiler,
            listOf(
                "--classfile",
                "--release",
                "--output",
                output.get().asFile.absolutePath,
                "--pg-conf",
                rules.absolutePath,
            ) +
                (listOf(jdk.get().metadata.installationPath.asFile) + libraries.files).flatMap {
                    listOf("--lib", it.absolutePath)
                } +
                classpath.files.flatMap { listOf("--classpath", it.absolutePath) } +
                classes.get().asFile.absolutePath,
            work,
        )
    }
}

private val RULES =
    """
    -dontobfuscate
    -keepattributes SourceFile,LineNumberTable
    -keep public class * { public protected *; }
    """
        .trimIndent()
