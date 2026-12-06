// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

package app.reseam.test

import app.reseam.patch.ExtClass
import app.reseam.patch.Type
import app.reseam.patch.before
import app.reseam.patch.klass
import app.reseam.patch.method
import app.reseam.patch.types.FieldRef

/** An extension each test defines with its own superclass; its methods are `external`. */
private object Guarded : ExtClass("app.reseam.test.Guarded") {
    val readField by static(returns = Type.Int)
    val callMethod by static()
}

private val shieldEntry = klass("com.example.Shield").method("entry")

val protectedFieldRead =
    fixturePatch(TestStrings.protectedFieldRead, TestStrings.protectedFieldReadDescription) {
        shieldEntry.before { call(Guarded.readField) }
        Guarded.readField.implement {
            returnValue(staticField(FieldRef("Lcom/example/Shield;", "guarded", Type.Int)))
        }
    }

val protectedMethodCall =
    fixturePatch(TestStrings.protectedMethodCall, TestStrings.protectedMethodCallDescription) {
        shieldEntry.before { call(Guarded.callMethod) }
        Guarded.callMethod.implement {
            callStatic("com.example.Shield", "shielded", "()V")
            returnVoid()
        }
    }
