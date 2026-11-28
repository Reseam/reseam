// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.test

import app.reseam.patch.Type
import app.reseam.patch.after
import app.reseam.patch.alwaysReturn
import app.reseam.patch.before
import app.reseam.patch.dex.Opcode
import app.reseam.patch.invoke
import app.reseam.patch.klass
import app.reseam.patch.method
import app.reseam.patch.point
import app.reseam.patch.reserveLocal
import app.reseam.patch.skipWhen

val afterEntryValues =
    fixturePatch(TestStrings.afterEntryValues, TestStrings.afterEntryValuesDescription) {
        val target = klass("com.example.HookTarget")
        repeat(5) { target.method("invokeGrowth").reserveLocal("growth$it", Type.Long) }
        target.method("invokeGrowth").after {
            callStatic("com.example.Observer", "entry", "(I)V", param(3))
        }
        val receiver = target.method("receiver").method
        val noRegister = runCatching {
            receiver.findFreeRegister(0, (0 until receiver.registersSize).toList())
        }
        check(noRegister.isFailure)
        target.method("temporaryReuse").after {
            val held = long(0x123456789abcdef0L)
            repeat(32) {
                callStatic("com.example.Observer", "wide", "(J)V", long(it.toLong()))
                callStatic("com.example.Observer", "scalar", "(I)V", int(it))
            }
            whenTrue(param(0)) {
                callStatic("com.example.Observer", "wide", "(J)V", held)
            } otherwise
                {
                    callStatic("com.example.Observer", "wide", "(J)V", held)
                }
            result.assign(held)
        }
        target.method("getFeatureSwitchValue").after {
            val marker = int(42)
            callStatic(
                "com.example.Observer",
                "record",
                "(ILjava/lang/String;JDLjava/lang/String;Ljava/lang/String;Ljava/lang/Object;)V",
                marker,
                param(0),
                paramOfType(Type.Long),
                param(2),
                lastParam,
                paramOfType(Type.String),
                result,
            )
        }
        target.method("receiver").after {
            callStatic(
                "com.example.Observer",
                "receiver",
                "(Lcom/example/HookTarget;)V",
                thisObject,
            )
        }
        target.method("resultOnly").after {
            result.assign(int(42))
        }
    }

val pointEntryValues =
    fixturePatch(TestStrings.pointEntryValues, TestStrings.pointEntryValuesDescription) {
        val reused =
            klass("com.example.HookTarget").method("getFeatureSwitchValue").point {
                opcode(Opcode.RETURN_OBJECT)
            }
        for (point in listOf(reused, reused.next { opcode(Opcode.RETURN_OBJECT) })) {
            point.captureArgumentAs("returned", 0).before {
                callStatic(
                    "com.example.Observer",
                    "point",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;)V",
                    param(0),
                    lastParam,
                    capture("returned"),
                )
            }
        }
    }

val pointAnchors =
    fixturePatch(TestStrings.pointAnchors, TestStrings.pointAnchorsDescription) {
        anchoredPoint.after { mark(10) }
        anchoredPoint.after { mark(20) }
        anchoredPoint.before { mark(30) }
        anchoredTwice.before { mark(40) }
        anchoredPoint.after { mark(50) }

        val replaced = anchorHost.method("replaced")
        val lostPoint = replaced.point { literal(2) }
        replaced.alwaysReturn()
        replaced.reserveLocal("afterReplacement", Type.Int)
        val lost = runCatching { lostPoint.before { mark(60) } }
        check(lost.isFailure)
    }

val reservedLocals =
    fixturePatch(TestStrings.reservedLocals, TestStrings.reservedLocalsDescription) {
        val carried = carry.reserveLocal("carried", Type.Int)
        val carriedWide = carry.reserveLocal("carriedWide", Type.Long)
        carry.before {
            callStatic("com.example.Observer", "scalar", "(I)V", local(carried))
            local(carried).assign(int(77))
            local(carriedWide).assign(long(0x1_0000_0001L))
        }
        carry
            .point { literal(8) }
            .after {
                callStatic("com.example.Observer", "pair", "(II)V", int(1), int(2))
            }
        carry
            .point { literal(9) }
            .after {
                callStatic("com.example.Observer", "scalar", "(I)V", local(carried))
                callStatic("com.example.Observer", "wide", "(J)V", local(carriedWide))
            }
    }

val capturedArguments =
    fixturePatch(TestStrings.capturedArguments, TestStrings.capturedArgumentsDescription) {
        greetCall
            .captureArgumentAs("host", 0)
            .captureArgumentAs("text", 1)
            .captureArgumentAs("count", 2)
            .before {
                callStatic(
                    "com.example.Observer",
                    "seen",
                    "(Lcom/example/ArgHost;Ljava/lang/String;I)V",
                    capture("host"),
                    capture("text"),
                    capture("count"),
                )
            }
        wideCall.captureArgumentAs("long", 1).captureArgumentAs("tail", 2).before {
            callStatic(
                "com.example.Observer",
                "wideSeen",
                "(JI)V",
                capture("long"),
                capture("tail"),
            )
        }
        val notInvoke = runCatching {
            argHost.method("run").point { literal(5) }.captureArgumentAs("x", 0).index
        }
        check(notInvoke.isFailure)
        val outOfRange = runCatching { greetCall.captureArgumentAs("x", 3).index }
        check(outOfRange.isFailure)
    }

val heldCaptures =
    fixturePatch(TestStrings.heldCaptures, TestStrings.heldCapturesDescription) {
        fun capturedFour(method: String) =
            writerHost
                .method(method)
                .point { literal(4) }
                .captureAs("four", Type.Int)
                .next { invokeStatic { name("take") } }
        capturedFour("single").before {
            callStatic("com.example.Observer", "take", "(I)V", capture("four"))
        }
        val replaced = runCatching {
            capturedFour("merged").before {
                callStatic("com.example.Observer", "take", "(I)V", capture("four"))
            }
        }
        files.write("assets/held-captures.txt", replaced.isFailure.toString().encodeToByteArray())
    }

val hookWrittenCaptures =
    fixturePatch(TestStrings.hookWrittenCaptures, TestStrings.hookWrittenCapturesDescription) {
        val four = writerHost.method("single").point { literal(4) }
        four.captureAs("four", Type.Int).after { capture("four").assign(int(9)) }
        four
            .captureAs("four", Type.Int)
            .next { invokeStatic { name("take") } }
            .before {
                callStatic("com.example.Observer", "take", "(I)V", capture("four"))
            }
    }

val capturesBeforeMerges =
    fixturePatch(TestStrings.capturesBeforeMerges, TestStrings.capturesBeforeMergesDescription) {
        writerHost
            .method("merged")
            .point { literal(5) }
            .captureAs("five", Type.Int)
            .after {
                callStatic("com.example.Observer", "take", "(I)V", capture("five"))
            }
    }

val unreadCaptures =
    fixturePatch(TestStrings.unreadCaptures, TestStrings.unreadCapturesDescription) {
        writerHost
            .method("merged")
            .point { literal(4) }
            .captureAs("four", Type.Int)
            .next { invokeStatic { name("take") } }
            .before { callStatic("com.example.Observer", "take", "(I)V", int(7)) }
    }

val capturesReadByBlocks =
    fixturePatch(TestStrings.capturesReadByBlocks, TestStrings.capturesReadByBlocksDescription) {
        fun four(method: String) =
            writerHost.method(method).point { literal(4) }.captureAs("four", Type.Int)
        // merged's flag is never written, while four is overwritten on the other branch.
        fun flagAndFour() =
            writerHost
                .method("merged")
                .point { opcode(Opcode.IF_EQZ) }
                .captureArgumentAs("flag", 0, Type.Int)
                .next { literal(4) }
                .captureAs("four", Type.Int)
        fun overwritten(attempt: Result<Unit>) =
            attempt.exceptionOrNull()?.message?.contains("capture 'four' in v1 is overwritten") ==
                true
        val after = runCatching {
            four("merged")
                .next { literal(5) }
                .after {
                    callStatic("com.example.Observer", "take", "(I)V", capture("four"))
                }
        }
        val skipped = runCatching {
            four("merged")
                .next { invokeStatic { name("take") } }
                .skipWhen {
                    callStatic("com.example.Observer", "skip", "(I)Z", capture("four"))
                }
        }
        four("single")
            .next { invokeStatic { name("take") } }
            .skipWhen {
                callStatic("com.example.Observer", "skip", "(I)Z", capture("four"))
            }
        flagAndFour()
            .next { invokeStatic { name("take") } }
            .skipWhen {
                callStatic("com.example.Observer", "skip", "(I)Z", capture("flag"))
            }
        flagAndFour()
            .next { literal(5) }
            .after {
                callStatic("com.example.Observer", "take", "(I)V", capture("flag"))
            }
        files.write(
            "assets/captures-read-by-blocks.txt",
            listOf(overwritten(after), overwritten(skipped)).joinToString("\n").encodeToByteArray(),
        )
    }

val registerWriters =
    fixturePatch(TestStrings.registerWriters, TestStrings.registerWritersDescription) {
        val single = takeCall("single").writer(0)
        single.after { mark(99) }
        val copied = takeCall("copied").writer(0)
        copied.after { mark(98) }
        val merged = runCatching { takeCall("merged").writer(0).index }
        val passed = runCatching { takeCall("passed").writer(0).index }
        val copiedParameter = runCatching { takeCall("copiedParameter").writer(0).index }
        files.write(
            "assets/register-writers.txt",
            listOf(merged.isFailure, passed.isFailure, copiedParameter.isFailure)
                .joinToString("\n")
                .encodeToByteArray(),
        )
    }
