// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use rustc_hash::{FxHashMap, FxHashSet};

use super::function::walk;
use super::surroundings::Surroundings;
use super::walked::{Reached, Walked};
use crate::a64::FunctionTable;
use crate::data::LoadedData;
use crate::error::Result;
use crate::file::{ElfImage, Section};
use crate::relocations::{relative_values, symbol_slots};

/// Functions of the C and C++ runtimes that never return.
const ENDLESS: [&str; 20] = [
    "_Exit",
    "_Unwind_Resume",
    "_ZSt17rethrow_exceptionSt13exception_ptr",
    "_ZSt9terminatev",
    "__android_log_assert",
    "__assert",
    "__assert2",
    "__cxa_bad_cast",
    "__cxa_bad_typeid",
    "__cxa_deleted_virtual",
    "__cxa_pure_virtual",
    "__cxa_rethrow",
    "__cxa_throw",
    "__cxa_throw_bad_array_new_length",
    "__stack_chk_fail",
    "_exit",
    "abort",
    "exit",
    "longjmp",
    "pthread_exit",
];

fn is_endless(symbol: &[u8]) -> bool {
    ENDLESS.iter().any(|name| name.as_bytes() == symbol)
}

/// The functions found so far, and what is left to look at.
pub(super) struct Discovery<'a> {
    image: &'a ElfImage,
    data: LoadedData,
    sections: Vec<(&'a Section, &'a [u8])>,
    entries: BTreeSet<u64>,
    /// Entries whose code is not walked, or was before something that changes it was found.
    waiting: Vec<u64>,
    /// Addresses the library or its code holds as it holds a function's. Some are labels inside
    /// a function, so they are looked at once every function that calls lead to is known.
    pointers: BTreeSet<u64>,
    functions: BTreeMap<u64, Reached>,
    /// Functions that never return, and the words that hold the addresses of imported ones.
    endless: FxHashSet<u64>,
    /// The functions that call or jump to each function.
    callers: FxHashMap<u64, Vec<u64>>,
}

impl<'a> Discovery<'a> {
    /// Starts from what the library records.
    pub(super) fn new(image: &'a ElfImage) -> Result<Self> {
        let sections = image
            .sections()
            .iter()
            .filter(|section| section.is_code())
            .map(|section| Ok((section, image.contents(section)?)))
            .collect::<Result<_>>()?;
        let mut discovery = Self {
            image,
            data: image.loaded_data(),
            sections,
            entries: BTreeSet::new(),
            waiting: Vec::new(),
            pointers: relative_values(image)?.into_iter().collect(),
            functions: BTreeMap::new(),
            endless: symbol_slots(image)?
                .into_iter()
                .filter_map(|(slot, name)| is_endless(name).then_some(slot))
                .collect(),
            callers: FxHashMap::default(),
        };
        for symbol in image.function_symbols()? {
            let symbol = symbol?;
            if is_endless(symbol.name) {
                discovery.endless.insert(symbol.value);
            }
            discovery.entry(symbol.value);
        }
        if let Some(table) = FunctionTable::read(image)? {
            table.starts(image).for_each(|start| discovery.entry(start));
        }
        Ok(discovery)
    }

    /// Finds every function the code reaches, by entry.
    pub(super) fn run(mut self) -> BTreeMap<u64, Reached> {
        self.walk_waiting();
        while !self.pointers.is_empty() {
            let mut pointers = std::mem::take(&mut self.pointers);
            pointers.retain(|pointer| !self.entries.contains(pointer));
            let labels: FxHashSet<u64> = pointers
                .iter()
                .filter_map(|&pointer| self.follow(pointer))
                .flat_map(|walked| walked.labels)
                .collect();
            for pointer in pointers {
                if !labels.contains(&pointer) && self.is_function(pointer) {
                    self.entry(pointer);
                    self.walk_waiting();
                }
            }
        }
        self.functions
    }

    fn walk_waiting(&mut self) {
        while let Some(entry) = self.waiting.pop() {
            self.walk(entry);
        }
    }

    fn walk(&mut self, entry: u64) {
        let Some(mut walked) = self.follow(entry) else {
            return;
        };
        let functions = std::mem::take(&mut walked.functions);
        self.pointers.extend(std::mem::take(&mut walked.pointers));
        for &callee in walked.called.iter().chain(&walked.left_for) {
            self.callers.entry(callee).or_default().push(entry);
        }
        let mut others = walked.left_for.iter();
        let endless = !walked.returns && others.all(|other| self.endless.contains(other));
        self.functions.insert(entry, walked.into());
        if endless {
            self.never_returns(entry);
        }
        for function in functions {
            self.entry(function);
        }
    }

    /// The code from `entry` to the next function.
    fn follow(&self, entry: u64) -> Option<Walked> {
        let surroundings = self.surroundings(entry)?;
        let section_end = surroundings.start + surroundings.code.len() as u64;
        let next = self.entries.range(entry + 4..).next();
        let end = next.map_or(section_end, |&next| next.min(section_end));
        Some(walk(surroundings, entry..end))
    }

    /// Whether `pointer` leads to a function, and not to what is or may be a label inside one.
    fn is_function(&self, pointer: u64) -> bool {
        let Some(surroundings) = self.surroundings(pointer) else {
            return false;
        };
        let before = self.functions.range(..pointer).next_back();
        let inside = before.is_some_and(|(_, walked)| {
            walked.incomplete || walked.holds_label(pointer, &surroundings)
        });
        !inside && self.follow(pointer).is_some_and(|walked| !walked.fragment)
    }

    /// Records that `entry` never returns. The functions that call it are walked again, since
    /// they went on past the call.
    fn never_returns(&mut self, entry: u64) {
        if self.endless.insert(entry) {
            for caller in self.callers.remove(&entry).unwrap_or_default() {
                self.walk_again(caller);
            }
        }
    }

    /// Records a function at `address`. The one before it ends there, so its code is walked
    /// again if it went further.
    fn entry(&mut self, address: u64) {
        if !address.is_multiple_of(4)
            || self.surroundings(address).is_none()
            || !self.entries.insert(address)
        {
            return;
        }
        self.waiting.push(address);
        let before = self.functions.range(..address).next_back();
        if let Some((&before, walked)) = before
            && walked.end() > address
        {
            self.walk_again(before);
        }
    }

    fn walk_again(&mut self, entry: u64) {
        if self.functions.remove(&entry).is_some() {
            self.waiting.push(entry);
        }
    }

    fn surroundings(&self, address: u64) -> Option<Surroundings<'_>> {
        let (section, code) = self.sections.iter().find(|(section, _)| {
            (section.address..section.address + section.size).contains(&address)
        })?;
        Some(Surroundings {
            image: self.image,
            data: &self.data,
            code,
            start: section.address,
            endless: &self.endless,
        })
    }
}
