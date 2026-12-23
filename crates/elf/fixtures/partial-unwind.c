// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

// The unwind table records some of these functions and leaves the others out, as in a library
// that links code built without unwind information.

extern int lookup(const char *key);

#define LEFT_OUT __attribute__((noinline, nouwtable))

__attribute__((noinline)) static int recorded(void) {
    return lookup("in both") + lookup("only in the recorded one");
}

LEFT_OUT static int left_out(void) {
    return lookup("in both") - lookup("only in the one left out");
}

LEFT_OUT static int left_out_too(void) {
    return lookup("in two left out") + left_out();
}

LEFT_OUT static int left_out_last(void) {
    return lookup("in two left out") + 1;
}

int exported_check(void) {
    return recorded() + left_out_too() + left_out_last();
}
