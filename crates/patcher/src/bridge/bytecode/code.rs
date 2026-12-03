// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::sync::Arc;

use boltffi::export;
use reseam_dex::{
    self as dex, AccessFlags, BlockOperand, BlockRegister, BlockStep, CodeItem, DexFile,
    IncomingBranches, Instruction as DexInsn, RegisterKind, TypeIdx,
};

mod entry;
mod returns;

use super::logged;
use super::mutation::{edit_mapping, growth_mapping};
use super::registers::incoming_words;
use crate::bridge::dex::convert::kotlin_to_dex;
use crate::bridge::dex::link::link_instructions;
use crate::bridge::dex::types::{
    CodeEdit, CodeOperand, CodePlacement, CodeRegister, CodeStep, Instruction,
};
use crate::bridge::handles::with_method_mut;
use crate::bridge::trace;
use crate::context::{Moved, method_mut};

/// Places code written over temporaries into method `m` and returns the edits that made, in
/// order. `protected` names registers the code must leave alone although nothing reads them yet.
/// `added` lists, sorted, the instructions earlier patches added to the method.
#[export]
pub fn emit_code(
    m: u32,
    placement: CodePlacement,
    steps: Vec<CodeStep>,
    protected: Vec<u16>,
    added: Vec<u32>,
) -> Result<Vec<CodeEdit>, String> {
    let templates: Vec<Instruction> = steps
        .iter()
        .filter_map(|step| match step {
            CodeStep::Instruction(instruction) => Some(instruction.template.clone()),
            CodeStep::Label(_) | CodeStep::Jump(_) => None,
        })
        .collect();
    link_instructions(&templates);
    let outcome = with_method_mut(m, |dex, loc| {
        let templates = logged(
            "convert emitted code",
            templates
                .iter()
                .map(|template| kotlin_to_dex(template, dex, Some(loc.dex_idx)))
                .collect::<dex::Result<Vec<_>>>(),
        )?;
        let method = logged("access method", method_mut(dex, loc))?
            .ok_or_else(|| format!("method handle {m} is missing"))?;
        let (id, flags) = (method.method, method.access_flags);
        let mut body = method.code.take().map(Arc::unwrap_or_clone);
        let code = Code {
            handle: m,
            dex,
            steps: &steps,
            templates,
            method: id,
            flags,
            incoming: dex.incoming_types(id, flags),
            protected,
            added: &added,
        };
        let edits = code.apply(&mut body, placement);
        let method = logged("restore method", method_mut(dex, loc))?
            .expect("emitting code leaves the method slot in place");
        method.code = body.map(Arc::new);
        if edits.is_ok() && matches!(placement, CodePlacement::Body) {
            method
                .access_flags
                .remove(AccessFlags::NATIVE | AccessFlags::ABSTRACT);
        }
        edits.map(Some)
    });
    crate::bridge::run_state::check_call()?;
    outcome.ok_or_else(|| format!("method handle {m} could not take emitted code"))
}

fn existing(body: &mut Option<CodeItem>) -> Result<&mut CodeItem, String> {
    body.as_mut()
        .ok_or_else(|| "the method has no code".to_owned())
}

/// Emitted code, its instructions converted into the method's DEX.
struct Code<'a> {
    handle: u32,
    dex: &'a DexFile,
    steps: &'a [CodeStep],
    templates: Vec<DexInsn>,
    method: dex::MethodIdx,
    flags: AccessFlags,
    incoming: Vec<TypeIdx>,
    protected: Vec<u16>,
    added: &'a [u32],
}

/// Where the parameters and the returned value an operand names are for one placement.
enum Frame<'a> {
    Incoming {
        base: u16,
    },
    Copies {
        copies: &'a entry::EntryCopies,
        returned: Option<u16>,
    },
}

impl Frame<'_> {
    fn register(&self, register: CodeRegister) -> Result<BlockRegister, String> {
        Ok(BlockRegister::Fixed(match (register, self) {
            (CodeRegister::Temporary(id), _) => return Ok(BlockRegister::Temporary(id)),
            (CodeRegister::Fixed(register), Self::Incoming { .. }) => register,
            (CodeRegister::Fixed(register), Self::Copies { copies, .. }) => copies.moved(register),
            (CodeRegister::Parameter(offset), Self::Incoming { base }) => base + offset,
            (CodeRegister::Parameter(offset), Self::Copies { copies, .. }) => copies.copy(offset),
            (CodeRegister::Returned, Self::Copies { returned, .. }) => {
                returned.ok_or("the return here returns no value")?
            }
            (CodeRegister::Returned, Self::Incoming { .. }) => {
                return Err("only code before a return reads the returned value".into());
            }
        }))
    }
}

impl Code<'_> {
    /// Places the code into `body`, or makes it the body.
    fn apply(
        &self,
        body: &mut Option<CodeItem>,
        placement: CodePlacement,
    ) -> Result<Vec<CodeEdit>, String> {
        if matches!(
            placement,
            CodePlacement::BeforeReturns | CodePlacement::Body
        ) && self
            .steps
            .iter()
            .any(|step| matches!(step, CodeStep::Jump(_)))
        {
            return Err("a jump to an instruction needs code placed before one instruction".into());
        }
        match placement {
            CodePlacement::AtEntry(index) => self.insert(
                existing(body)?,
                index,
                IncomingBranches::Skip,
                TryCoverage::Exclude,
            ),
            CodePlacement::Before(index) => self.insert(
                existing(body)?,
                index,
                IncomingBranches::Skip,
                TryCoverage::ExcludeReleasedLocks,
            ),
            CodePlacement::OnEveryPath(index) => self.insert(
                existing(body)?,
                index,
                IncomingBranches::Enter,
                TryCoverage::ExcludeReleasedLocks,
            ),
            CodePlacement::BeforeReturns => self.before_returns(existing(body)?),
            CodePlacement::Body => {
                let dex = self.dex;
                let proto = dex.proto_descriptor(&dex.proto(dex.method_id(self.method).proto));
                let incoming = logged("replacement frame", incoming_words(&proto, self.flags))?;
                let mut replacement = logged(
                    "replacement frame",
                    CodeItem::new(incoming, incoming, 0, Vec::new()),
                )?;
                let block = self.block(&Frame::Incoming { base: 0 })?;
                let start = self
                    .insert_block(&mut replacement, 0, IncomingBranches::Skip, &block, &[])?
                    .start;
                *body = Some(replacement);
                trace::body_replaced(self.handle, start);
                Ok(Vec::new())
            }
        }
    }

    /// Code at one instruction reads the live parameter registers, unless the method's own code may
    /// have reused one by then: the parameters are then read as the method was entered. A write by
    /// code a patch added is a hook's, which code added after it sees.
    fn insert(
        &self,
        body: &mut CodeItem,
        index: u32,
        branches: IncomingBranches,
        tries: TryCoverage,
    ) -> Result<Vec<CodeEdit>, String> {
        let at = index as usize;
        let base = body.registers_size() - body.ins_size();
        let parameters = self.parameters();
        if !parameters
            .iter()
            .any(|(&offset, &kind)| entry::overwritten(body, at, base + offset, kind, self.added))
        {
            let block = self.block(&Frame::Incoming { base })?;
            return self.place(body, at, branches, tries, &block, &self.protected);
        }
        self.with_entry_copies(body, &parameters, |body, copies, protected, moved| {
            let block = self.block(&Frame::Copies {
                copies,
                returned: None,
            })?;
            self.place(body, moved.starts()[at], branches, tries, &block, protected)
        })
    }

    /// Inserts `block` into the method's body before `at`.
    fn place(
        &self,
        body: &mut CodeItem,
        at: usize,
        branches: IncomingBranches,
        tries: TryCoverage,
        block: &[BlockStep],
        protected: &[u16],
    ) -> Result<Vec<CodeEdit>, String> {
        let base = body.registers_size() - body.ins_size();
        let inserted = self.insert_block(body, at, branches, block, protected)?;
        let range = inserted.start..inserted.end;
        match tries {
            TryCoverage::Exclude => body.exclude_from_tries(range),
            TryCoverage::ExcludeReleasedLocks => body.exclude_from_released_locks(range),
        }
        let mut edits = Vec::new();
        if let Some(growth) = inserted.growth {
            trace::moved(self.handle, &growth.map, Moved::Rewrite);
            edits.push(CodeEdit::Grow(growth_mapping(
                base,
                growth.registers,
                growth.map,
            )?));
        }
        trace::wrote(
            self.handle,
            &inserted.insertion,
            Moved::Insertion,
            inserted.start,
        );
        edits.push(CodeEdit::Insert(edit_mapping(inserted.insertion)?));
        Ok(edits)
    }

    fn insert_block(
        &self,
        body: &mut CodeItem,
        at: usize,
        branches: IncomingBranches,
        block: &[BlockStep],
        protected: &[u16],
    ) -> Result<dex::BlockInsertion, String> {
        logged(
            "emit code",
            dex::insert_block(
                body,
                at,
                block,
                branches,
                &self.incoming,
                protected,
                self.dex,
            ),
        )
    }

    /// The steps as a block, with parameters and the returned value where `frame` has them.
    fn block(&self, frame: &Frame<'_>) -> Result<Vec<BlockStep>, String> {
        let mut templates = self.templates.iter();
        self.steps
            .iter()
            .map(|step| match step {
                CodeStep::Label(label) => Ok(BlockStep::Label(*label)),
                CodeStep::Jump(index) => Ok(BlockStep::Jump(*index as usize)),
                CodeStep::Instruction(instruction) => Ok(BlockStep::Instruction {
                    instruction: templates
                        .next()
                        .expect("each instruction has its template")
                        .clone(),
                    operands: instruction
                        .operands
                        .iter()
                        .map(|operand| {
                            let register = frame.register(operand.register)?;
                            Ok(BlockOperand {
                                register,
                                kind: kind(operand),
                            })
                        })
                        .collect::<Result<_, String>>()?,
                    target: instruction.target,
                }),
            })
            .collect()
    }

    fn operands(&self) -> impl Iterator<Item = &CodeOperand> {
        self.steps
            .iter()
            .filter_map(|step| match step {
                CodeStep::Instruction(instruction) => Some(&instruction.operands),
                CodeStep::Label(_) | CodeStep::Jump(_) => None,
            })
            .flatten()
    }
}

/// Which try ranges around the instruction inserted code goes before also cover the code.
#[derive(Clone, Copy)]
enum TryCoverage {
    /// None: what the code throws leaves the method, as it would from code outside the method's.
    Exclude,
    /// All but those whose handler releases a lock the method has released by then: rethrowing
    /// through that handler would release the lock twice, which fails verification.
    ExcludeReleasedLocks,
}

fn kind(operand: &CodeOperand) -> RegisterKind {
    RegisterKind::of(&operand.type_descriptor)
}
