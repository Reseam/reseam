// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Finding functions and branches in the original library.

use std::collections::BTreeMap;

use rustc_hash::FxHashSet;

use super::Editor;
use crate::code::Code;
use crate::data::data_addresses;
use crate::error::{ElfError, Result};
use crate::{Branch, Function, Pattern, Query};

/// What meets a query's constraints: functions by start address, and how many matches lie in code
/// no function is known to hold.
#[derive(Default)]
struct Matches {
    functions: BTreeMap<u64, Function>,
    unplaced: usize,
}

impl Matches {
    /// The only function, or the one at the index `query` names.
    fn take(self, query: &Query<'_>) -> Result<Function> {
        let mut functions: Vec<Function> = self.functions.into_values().collect();
        let count = functions.len();
        match query.nth {
            None if count == 1 => Ok(functions.remove(0)),
            Some(index) if index < count => Ok(functions.remove(index)),
            _ => Err(ElfError::Match {
                query: query.to_string(),
                count,
                unplaced: self.unplaced,
            }),
        }
    }
}

impl Editor {
    /// The function of the original library matching `query`. When the unwind table leaves out code
    /// the query matches and has no answer to it, the code is walked for one.
    pub fn find_function(&self, query: &Query<'_>) -> Result<Function> {
        let matches = self.matches(query, Self::code)?;
        let left_out = matches.unplaced > 0 && self.code()?.is_from_table();
        let found = match matches.take(query) {
            Err(_) if left_out => self.matches(query, Self::walked)?.take(query),
            taken => taken,
        };
        self.image.release_pages();
        found
    }

    fn matches(&self, query: &Query<'_>, code: fn(&Self) -> Result<&Code>) -> Result<Matches> {
        let mut matches = query
            .symbol
            .map(|symbol| self.image.symbol_functions(symbol))
            .transpose()?
            .map(|functions| Matches {
                functions: by_address(functions.into_iter()),
                unplaced: 0,
            });
        let constraints = (query.strings.iter())
            .map(|text| self.referencing(text.as_bytes(), code))
            .chain((query.patterns.iter()).map(|pattern| self.holding(pattern, code(self)?)));
        for matching in constraints {
            let matching = matching?;
            matches = Some(match matches {
                Some(mut matches) => {
                    let known = &matching.functions;
                    matches
                        .functions
                        .retain(|address, _| known.contains_key(address));
                    matches.unplaced = matches.unplaced.min(matching.unplaced);
                    matches
                }
                None => matching,
            });
        }
        Ok(matches.unwrap_or_default())
    }

    /// The functions whose code computes the address of `text`, by start address.
    fn referencing(&self, text: &[u8], code: fn(&Self) -> Result<&Code>) -> Result<Matches> {
        let targets: FxHashSet<u64> = data_addresses(&self.image, text)?.into_iter().collect();
        if targets.is_empty() {
            return Ok(Matches::default());
        }
        let references = code(self)?.references(&self.image)?;
        Ok(Matches {
            functions: by_address(references.referencing(&targets).into_iter()),
            unplaced: references.unplaced(&targets),
        })
    }

    /// The functions whose code holds a match of `pattern`, by start address.
    fn holding(&self, pattern: &Pattern, code: &Code) -> Result<Matches> {
        let mut matches = Matches::default();
        for section in self
            .image
            .sections()
            .iter()
            .filter(|section| section.is_code())
        {
            for offset in pattern.matches(self.image.contents(section)?) {
                let start = section.address + offset as u64;
                let last = start + pattern.len() as u64 - 1;
                match code.function(&self.image, start)? {
                    Some(function) if function.contains(last) => {
                        matches.functions.insert(function.address, function);
                    }
                    Some(_) => {}
                    None => matches.unplaced += 1,
                }
            }
        }
        Ok(matches)
    }

    /// The one conditional branch whose bytes a match of `pattern` in `function`'s code covers.
    pub fn find_branch(&self, function: Function, pattern: &Pattern) -> Result<Branch> {
        let code = self.code()?;
        let mut branches = Vec::new();
        for offset in pattern.matches(self.function_code(function)?) {
            let start = function.address + offset as u64;
            branches.extend(
                code.conditional_branches(&self.image, start..start + pattern.len() as u64)?,
            );
        }
        match branches[..] {
            [branch] => Ok(branch),
            _ => Err(ElfError::Branch {
                pattern: pattern.to_string(),
                function,
                count: branches.len(),
            }),
        }
    }

    fn function_code(&self, function: Function) -> Result<&[u8]> {
        let size =
            usize::try_from(function.size).map_err(|_| ElfError::Unmapped(function.address))?;
        self.image.loaded(function.address, size)
    }

    /// Where the functions lie, read on first use. AArch64 functions are bounded by the unwind
    /// table, 32-bit ARM ones by walking the code.
    fn code(&self) -> Result<&Code> {
        if let Some(code) = self.code.get() {
            return Ok(code);
        }
        let code = Code::read(&self.image)?;
        Ok(self.code.get_or_init(|| code))
    }

    /// Where the functions lie by walking the code of an AArch64 library, table or not.
    fn walked(&self) -> Result<&Code> {
        if let Some(code) = self.walked.get() {
            return Ok(code);
        }
        let code = Code::walk(&self.image)?;
        Ok(self.walked.get_or_init(|| code))
    }
}

fn by_address(functions: impl Iterator<Item = Function>) -> BTreeMap<u64, Function> {
    functions
        .map(|function| (function.address, function))
        .collect()
}
