// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cell::RefCell;
use std::sync::Arc;

use boltffi::export;
use reseam_dex::{self as dex, AccessFlags};

use crate::bridge::changes::mutation_revision;
use crate::bridge::dex::types::{InstructionJumps, MethodEdit, RegisterWriters};
use crate::bridge::handles::{with_code, with_method_mut};
use crate::bridge::trace;
use crate::context::{Moved, code_mut, method_mut};

use super::logged;

/// The register words a method with prototype `proto` and these flags is entered with.
pub(super) fn incoming_words(proto: &str, flags: AccessFlags) -> dex::Result<u16> {
    let receiver = if flags.contains(AccessFlags::STATIC) {
        dex::Receiver::Absent
    } else {
        dex::Receiver::Present
    };
    let words: u32 = dex::argument_kinds(proto, receiver)?
        .into_iter()
        .map(|kind| u32::from(kind.words()))
        .sum();
    u16::try_from(words).map_err(|_| dex::DexError::Invalid {
        section: "invoke",
        reason: "incoming register words exceed 65535".into(),
    })
}

#[export]
pub fn ensure_outs_size(m: u32, min_outs_size: u16) {
    with_method_mut(m, |dex, loc| {
        let code = logged("ensure outgoing registers", code_mut(dex, loc))?
            .ok_or_else(|| format!("method handle {m} has no code"))?;
        code.ensure_outs_size(min_outs_size);
        Ok(Some(()))
    });
}

#[export]
pub fn grow_local_registers(
    m: u32,
    additional_locals: u16,
    protected: Vec<u16>,
) -> Result<MethodEdit, String> {
    let outcome = with_method_mut(m, |dex, loc| {
        let method = logged("access method", method_mut(dex, loc))?
            .ok_or_else(|| format!("method handle {m} is missing"))?;
        let (id, flags) = (method.method, method.access_flags);
        let mut code = method
            .code
            .take()
            .map(Arc::unwrap_or_clone)
            .ok_or_else(|| format!("method handle {m} has no code"))?;
        let incoming = dex.incoming_types(id, flags);
        let base = code.registers_size() - code.ins_size();
        let indices = logged(
            "grow method registers",
            dex::grow_registers(&mut code, additional_locals, &incoming, &protected, dex),
        );
        logged("restore method code", method_mut(dex, loc))?
            .expect("frame growth leaves the method slot in place")
            .code = Some(Arc::new(code));
        let map = indices?;
        trace::moved(m, &map, Moved::Rewrite);
        super::mutation::growth_mapping(base, additional_locals, map).map(Some)
    });
    crate::bridge::run_state::check_call()?;
    outcome.ok_or_else(|| format!("method handle {m} could not grow"))
}

#[export]
pub fn find_free_register(m: u32, at_index: u32, exclude: Vec<u16>) -> Option<u16> {
    with_code(m, |_, code| {
        dex::find_free_register(code, at_index as usize, &exclude)
    })
}

/// The control flow of a method as it is at one mutation revision.
struct MethodFlow {
    method: u32,
    revision: u64,
    definitions: Option<dex::Definitions>,
}

thread_local! {
    /// The method [`register_writers`] was asked about last. A patch traces
    /// several registers of one method in a row, each over the same control flow.
    static FLOW: RefCell<Option<MethodFlow>> = const { RefCell::new(None) };
}

pub(in crate::bridge) fn reset() {
    FLOW.with_borrow_mut(Option::take);
}

#[export]
pub fn register_writers(m: u32, index: u32, register: u16) -> Option<RegisterWriters> {
    with_code(m, |_, code| {
        FLOW.with_borrow_mut(|flow| {
            let revision = mutation_revision();
            let flow = match flow {
                Some(flow) if (flow.method, flow.revision) == (m, revision) => flow,
                _ => flow.insert(MethodFlow {
                    method: m,
                    revision,
                    definitions: dex::Definitions::of(code),
                }),
            };
            let (indices, from_entry) =
                flow.definitions
                    .as_ref()?
                    .reaching(code, index as usize, register)?;
            Some(RegisterWriters {
                indices: indices.into_iter().map(|index| index as u32).collect(),
                from_entry,
            })
        })
    })
}

#[export]
pub fn instruction_jumps(m: u32, index: u32) -> Option<InstructionJumps> {
    with_code(m, |_, code| {
        let jumps = dex::jumps(code, index as usize)?;
        let (case_keys, case_targets) = jumps
            .cases
            .into_iter()
            .map(|(key, target)| (key, target as u32))
            .unzip();
        Some(InstructionJumps {
            falls_through: jumps.falls_through.map(|index| index as u32),
            branch: jumps.branch.map(|index| index as u32),
            case_keys,
            case_targets,
        })
    })
}

#[export]
pub fn jump_sources(m: u32, index: u32) -> Option<Vec<u32>> {
    with_code(m, |_, code| {
        dex::jump_sources(code, index as usize)
            .map(|sources| sources.into_iter().map(|source| source as u32).collect())
    })
}
