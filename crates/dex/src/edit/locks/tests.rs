// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::instruction::Instruction;
use crate::model::code::{CatchHandler, CodeItem, TryItem};

fn code_item(instructions: Vec<Instruction>) -> CodeItem {
    CodeItem {
        registers_size: 4,
        ins_size: 0,
        outs_size: 0,
        debug_info: None,
        instructions,
        tries: Vec::new(),
        catch_handlers: Vec::new(),
    }
}

/// `synchronized (v3) { nop }` as compilers emit it: the catch-all range runs past the
/// `monitor-exit` to the return, and its handler releases the lock again before rethrowing.
fn synchronized_block() -> CodeItem {
    use Instruction::{MonitorEnter, MonitorExit, MoveException, Nop, ReturnVoid, Throw};
    let mut code = code_item(vec![
        MonitorEnter { ref_: 3 },
        Nop,
        MonitorExit { ref_: 3 },
        ReturnVoid,
        MoveException { dest: 1 },
        MonitorExit { ref_: 3 },
        Throw { exception: 1 },
    ]);
    code.tries = vec![TryItem {
        start_addr: 1,
        insn_count: 3,
        handler_idx: 0,
    }];
    code.catch_handlers = vec![CatchHandler {
        typed_catches: Vec::new(),
        catch_all_addr: Some(4),
    }];
    code
}

#[test]
fn code_after_a_released_lock_leaves_its_handler() {
    let mut code = synchronized_block();
    code.exclude_from_released_locks(3..4);
    assert_eq!(
        code.tries,
        [TryItem {
            start_addr: 1,
            insn_count: 2,
            handler_idx: 0,
        }]
    );
}

#[test]
fn code_holding_the_lock_keeps_its_handler() {
    let mut code = synchronized_block();
    let tries = code.tries.clone();
    code.exclude_from_released_locks(1..2);
    assert_eq!(code.tries, tries);
}

#[test]
fn a_branch_that_skips_the_lock_does_not_hold_it() {
    use Instruction::{IfEqz, MonitorEnter, MonitorExit, MoveException, Nop, ReturnVoid, Throw};
    // `if (v0 != 0) synchronized (v3) { nop }; return`, the branch landing on the return.
    let mut code = code_item(vec![
        IfEqz { a: 0, offset: 5 },
        MonitorEnter { ref_: 3 },
        Nop,
        MonitorExit { ref_: 3 },
        ReturnVoid,
        MoveException { dest: 1 },
        MonitorExit { ref_: 3 },
        Throw { exception: 1 },
    ]);
    code.tries = vec![TryItem {
        start_addr: 3,
        insn_count: 3,
        handler_idx: 0,
    }];
    code.catch_handlers = vec![CatchHandler {
        typed_catches: Vec::new(),
        catch_all_addr: Some(6),
    }];
    code.exclude_from_released_locks(4..5);
    assert_eq!(
        code.tries,
        [TryItem {
            start_addr: 3,
            insn_count: 2,
            handler_idx: 0,
        }]
    );
}

#[test]
fn a_lock_taken_twice_is_held_until_its_last_release() {
    use Instruction::{MonitorEnter, MonitorExit, MoveException, Nop, ReturnVoid, Throw};
    // `synchronized (v3) { synchronized (v3) { nop } nop }`
    let mut code = code_item(vec![
        MonitorEnter { ref_: 3 },
        MonitorEnter { ref_: 3 },
        Nop,
        MonitorExit { ref_: 3 },
        Nop,
        MonitorExit { ref_: 3 },
        ReturnVoid,
        MoveException { dest: 1 },
        MonitorExit { ref_: 3 },
        Throw { exception: 1 },
    ]);
    code.tries = vec![TryItem {
        start_addr: 1,
        insn_count: 6,
        handler_idx: 0,
    }];
    code.catch_handlers = vec![CatchHandler {
        typed_catches: Vec::new(),
        catch_all_addr: Some(7),
    }];
    let tries = code.tries.clone();
    code.exclude_from_released_locks(4..5);
    assert_eq!(code.tries, tries);
    code.exclude_from_released_locks(6..7);
    assert_eq!(code.tries[0].insn_count, 5);
}

#[test]
fn a_lock_released_through_another_register_is_held() {
    use Instruction::{
        MonitorEnter, MonitorExit, MoveException, MoveObject, Nop, ReturnVoid, Throw,
    };
    let mut code = code_item(vec![
        MoveObject { dest: 2, src: 3 },
        MonitorEnter { ref_: 3 },
        Nop,
        MonitorExit { ref_: 2 },
        ReturnVoid,
        MoveException { dest: 1 },
        MonitorExit { ref_: 2 },
        Throw { exception: 1 },
    ]);
    code.tries = vec![TryItem {
        start_addr: 2,
        insn_count: 3,
        handler_idx: 0,
    }];
    code.catch_handlers = vec![CatchHandler {
        typed_catches: Vec::new(),
        catch_all_addr: Some(5),
    }];
    let tries = code.tries.clone();
    code.exclude_from_released_locks(2..3);
    assert_eq!(code.tries, tries);
}
