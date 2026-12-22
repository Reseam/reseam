// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

// Functions without unwind information, in the shapes compilers and linkers give them. Each
// place a lookup should find loads the address of its own string.

.macro text string
    .section .rodata.strings, "aMS", @progbits, 1
.Ltext\@:
    .asciz "\string"
    .text
    adrp x0, .Ltext\@
    add x0, x0, :lo12:.Ltext\@
.endm

.macro local name
    .p2align 2
    .type \name, %function
\name:
.endm

.macro exported name
    .globl \name
    local \name
.endm

    .text

exported entry
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    bl switch
    bl rotated_loop
    bl tail_calls
    bl shares_frame_code
    bl unbounded_switch
    bl moved_by_linker
    cbz w0, 1f
    bl calls_failure
1:
    adrp x0, handlers
    add x0, x0, :lo12:handlers
    ldp x29, x30, [sp], #16
    b lookup

local switch
    str x30, [sp, #-16]!
    cmp w0, #2
    b.hi 4f
    adrp x9, .Lcases
    mov w8, w0
    add x9, x9, :lo12:.Lcases
    adr x10, 1f
    ldrb w11, [x9, x8]
    add x10, x10, x11, lsl #2
    br x10
1:  text "first case"
    b 4f
2:  text "second case"
    b 4f
3:  text "third case"
4:  bl lookup
    ldr x30, [sp], #16
    ret
    .section .rodata.cases, "a"
.Lcases:
    .byte (1b - 1b) / 4, (2b - 1b) / 4, (3b - 1b) / 4
    .text

// Entered at its condition, so nothing reaches the body before it.
local rotated_loop
    mov w8, #4
    b 2f
1:  text "loop body"
    sub w8, w8, #1
2:  cbnz w8, 1b
    ret

// Jumps over the function between them.
local tail_calls
    stp x29, x30, [sp, #-16]!
    bl lookup
    ldp x29, x30, [sp], #16
    b tail_called

local unreachable
    text "nothing leads here"
    ret

local tail_called
    text "tail called"
    ret

// Never returns, which only `abort` tells.
local fails
    stp x29, x30, [sp, #-16]!
    text "fails"
    bl abort

local calls_failure
    stp x29, x30, [sp, #-32]!
    text "calls a function that never returns"
    bl fails

local unreachable_after_failure
    text "nothing leads here either"
    ret

// Its prologue and epilogue are functions of their own.
local shares_frame_code
    mov x16, x30
    bl shared_prologue
    bl lookup
    text "between shared frame code"
    bl shared_epilogue
    mov x30, x16
    ret

local shared_prologue
    stp x29, x16, [sp, #-32]!
    stp x20, x19, [sp, #16]
    ret

local shared_epilogue
    ldp x20, x19, [sp, #16]
    ldp x29, x16, [sp], #32
    ret

// Nothing checks the index, so nothing tells how long the table is.
local unbounded_switch
    str x30, [sp, #-16]!
    text "before an unbounded switch"
    ldrb w8, [x0]
    adrp x9, .Lunbounded
    add x9, x9, :lo12:.Lunbounded
    adr x10, 1f
    ldrb w11, [x9, x8]
    add x10, x10, x11, lsl #2
    br x10
1:  text "case of an unbounded switch"
    ldr x30, [sp], #16
    ret
    .section .rodata.unbounded, "a"
.Lunbounded:
    .byte 0
    .text

// A linker moves an instruction like this to keep clear of a Cortex-A53 erratum.
local moved_by_linker
    mov w1, #1
    b moved
returned:
    text "after a moved instruction"
    ret

local pointed
    text "called through a table"
    ret

// Jumps to labels held in a table, as an interpreter does.
local interprets
    str x30, [sp, #-16]!
    text "interprets"
    adrp x9, labels
    add x9, x9, :lo12:labels
    ldr x10, [x9, x1, lsl #3]
    br x10
label:
    text "label of an interpreter"
    ldr x30, [sp], #16
    ret

moved:
    mov w2, #2
    b returned

    .section .data.rel.ro, "aw"
    .p2align 3
handlers:
    .quad pointed
    .quad interprets
labels:
    .quad label
