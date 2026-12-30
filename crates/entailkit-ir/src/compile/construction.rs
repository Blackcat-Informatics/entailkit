// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The admission of a constructor of triple terms. The names of triple terms
//! are of the `construction-exercise` feature alone.

#[cfg(feature = "construction-exercise")]
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{
    Account, Digest, KeyWriter, Quantity, SourcePath, bytes_of, gather_bytes, key_bytes,
    lists_bytes, map_bytes,
};
use entailkit_terms::{SymbolId, Term, TermError, TermId, Type};

use super::{Compiler, Fault, Step, diagnostic, slot};
use crate::draft::Sign;
use crate::error::{ConstructionFault, TheoryError};
#[cfg(feature = "construction-exercise")]
use crate::theory::NamedStructure;
use crate::theory::{Rule, SignedAtom, constructed, constructions};

mod flow;

/// The most bytes that a walk over the nodes of a term requests.
pub(super) fn walked(nodes: u64) -> u64 {
    lists_bytes::<TermId>(1, usize::try_from(nodes).unwrap_or(usize::MAX))
}

impl<A: Account + ?Sized> Compiler<'_, '_, A> {
    /// Checks that each use of the constructor in an atom is an argument of
    /// the head of a rule, applied to parts that are constants or variables of
    /// the rule.
    ///
    /// The check takes a step for each node of the atom.
    pub(super) fn check_constructions(
        &mut self,
        atom: TermId,
        width: usize,
        head: bool,
        path: &SourcePath,
    ) -> Result<(), Fault> {
        if self.constructor.is_none() {
            return Ok(());
        }
        let stored = |error: TermError| Fault::Here(Step::Whole, error.into());
        let nodes = self.store.expanded_size(atom).map_err(stored)?;
        self.reserve(nodes)?;
        let mark = self.memory.held();
        self.work(walked(nodes))?;
        let fault = self.misbuilt(atom, width, head);
        self.memory.rewind(mark, &mut *self.account);
        let fault = fault.map_err(stored)?;
        if let Some(fault) = fault {
            self.report_construction(path.clone(), fault);
            return Err(Fault::Reported);
        }
        Ok(())
    }

    /// The first fault of a use of the constructor in an atom.
    fn misbuilt(
        &self,
        atom: TermId,
        width: usize,
        head: bool,
    ) -> Result<Option<ConstructionFault>, TermError> {
        let width = u32::try_from(width).unwrap_or(u32::MAX);
        let Term::App { arguments, .. } = self.store.term(atom)? else {
            return Ok(None);
        };
        for &argument in arguments {
            if self.uses(argument)? == 0 {
                continue;
            }
            if !head {
                return Ok(Some(ConstructionFault::Place));
            }
            let Some(parts) = constructed(&self.store, self.constructor, argument)? else {
                return Ok(Some(ConstructionFault::Nested));
            };
            for (position, part) in (0_u32..).zip(parts) {
                let read = match self.store.term(part)? {
                    Term::Const(_) => true,
                    Term::Bound { index, .. } => *index < width,
                    _ => false,
                };
                if !read {
                    return Ok(Some(ConstructionFault::Part { position }));
                }
            }
        }
        Ok(None)
    }

    /// The number of uses of the constructor in a term, at every depth.
    ///
    /// The caller holds [`walked`] for the nodes of the term.
    fn uses(&self, term: TermId) -> Result<u32, TermError> {
        let mut found = 0_u32;
        let mut open = alloc::vec![term];
        while let Some(term) = open.pop() {
            match self.store.term(term)? {
                Term::Const(symbol) if Some(*symbol) == self.constructor => {
                    found = found.saturating_add(1);
                }
                Term::Const(_) | Term::Free(_) | Term::Bound { .. } => {}
                Term::App { head, arguments } => {
                    open.push(*head);
                    open.extend(arguments);
                }
                Term::Lam { body, .. } => open.push(*body),
            }
        }
        Ok(found)
    }

    /// Reads the constructor of triple terms: one symbol, whose type takes
    /// three arguments to the member of a sort.
    pub(super) fn lower_constructor(&mut self) {
        let draft = self.draft;
        for (position, (_, &symbol)) in (0_u32..).zip(draft.constructors.iter()) {
            if !self.proceeds() || self.reserve(1).is_err() {
                break;
            }
            let path = SourcePath::root().field("constructors").index(position);
            if let Err(error) = draft.symbols.get(symbol) {
                self.report(path, error.into());
                continue;
            }
            let Some(symbol) = slot(&self.symbols, symbol.index()).copied().flatten() else {
                continue;
            };
            let known = *self.constructor.get_or_insert(symbol);
            if known != symbol || !matches!(self.builds(symbol), Ok(true)) {
                self.report_named(
                    path,
                    |store| store.symbol_name(symbol),
                    |constructor| TheoryError::Construction {
                        constructor,
                        fault: ConstructionFault::Constructor,
                    },
                );
            }
        }
    }

    /// Whether the type of a symbol takes three arguments to the member of
    /// a sort.
    fn builds(&self, symbol: SymbolId) -> Result<bool, TermError> {
        let mut ty = self.store.symbol_type(symbol)?;
        for _ in 0..3 {
            let Type::Arrow { result, .. } = self.store.ty(ty)? else {
                return Ok(false);
            };
            ty = result;
        }
        Ok(matches!(self.store.ty(ty)?, Type::Base(_)))
    }

    /// Reads the constants that name a triple term. A name has the type that
    /// the constructor results in, so the constructor itself is none.
    #[cfg(feature = "construction-exercise")]
    pub(super) fn lower_structures(&mut self) -> Vec<NamedStructure> {
        let draft = self.draft;
        let mut structures = Vec::new();
        let count = draft.structures.len();
        let mark = self.memory.held();
        let sets = map_bytes::<TermId>(count)
            .saturating_add(map_bytes::<[TermId; 3]>(count))
            .saturating_add(map_bytes::<TermId>(count.saturating_mul(3)));
        if self.work(sets).is_err() {
            return structures;
        }
        let (mut names, mut wholes, mut used) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (position, (_, &(constant, term))) in (0_u32..).zip(draft.structures.iter()) {
            if !self.proceeds() || self.reserve(5).is_err() {
                break;
            }
            let path = SourcePath::root().field("structures").index(position);
            let name = self.root(constant, &path.clone().field("constant"));
            let term = self.root(term, &path.clone().field("term"));
            let (Some(name), Some(term)) = (name, term) else {
                continue;
            };
            if self.constructor.is_none() {
                self.report(
                    path,
                    TheoryError::Construction {
                        constructor: Box::default(),
                        fault: ConstructionFault::Constructor,
                    },
                );
                continue;
            }
            let constant = |term| matches!(self.store.term(term), Ok(Term::Const(_)));
            let parts = constructed(&self.store, self.constructor, term)
                .ok()
                .flatten();
            let result = self.store.type_of(term);
            let item = constant(name) && result.is_ok() && self.store.type_of(name) == result;
            let parts = parts.filter(|parts| item && parts.iter().all(|&at| constant(at)));
            let Some(parts) = parts else {
                self.report_construction(path, ConstructionFault::Name);
                continue;
            };
            used.extend(parts);
            let fault = if used.contains(&name) {
                Some(ConstructionFault::Circular)
            } else if !names.insert(name) || !wholes.insert(parts) {
                Some(ConstructionFault::Renamed)
            } else {
                None
            };
            if let Some(fault) = fault {
                self.report_construction(path, fault);
            } else if self
                .list(&mut structures, NamedStructure { name, parts })
                .is_err()
            {
                break;
            }
        }
        drop((names, wholes, used));
        self.memory.rewind(mark, &mut *self.account);
        structures
    }

    /// Refuses each rule with a construction whose conclusions reach a
    /// relation that its body reads, through any rules. When there is none,
    /// refuses each rule whose construction is made from values that another
    /// recursion creates without end.
    ///
    /// The walk from one head takes a step for each rule it reads and one
    /// for each literal of those. Only a theory with an existential rule takes
    /// the steps of the second search, since no other rule creates a value.
    pub(super) fn check_recursion(&mut self, rules: &[Rule]) {
        let building = core::mem::take(&mut self.building);
        let listed = bytes_of::<(u32, usize)>(building.capacity());
        if !building.is_empty() && !self.spent() {
            self.walk_constructions(rules, &building);
            let creates = rules.iter().any(|rule| rule.existentials > 0);
            if creates && self.diagnostics.is_empty() {
                self.check_ends(rules, &building);
            }
        }
        drop(building);
        self.account.release(Quantity::Memory, listed);
    }

    /// Refuses each construction made from values without end.
    fn check_ends(&mut self, rules: &[Rule], building: &[(u32, usize)]) {
        let mark = self.memory.held();
        match self.endless(rules) {
            Ok(endless) => {
                for &(clause, place) in building {
                    if endless.get(place) == Some(&true) {
                        let path = SourcePath::root().field("rules").index(clause);
                        self.report_construction(path.field("head"), ConstructionFault::Unbounded);
                    }
                }
            }
            Err(Fault::Here(_, error)) => self.report(SourcePath::root(), error),
            // The account or the step ceiling refused.
            Err(Fault::Part(..) | Fault::Reported) => {}
        }
        self.memory.rewind(mark, &mut *self.account);
    }

    /// Walks from the head of each rule that builds a triple term.
    fn walk_constructions(&mut self, rules: &[Rule], building: &[(u32, usize)]) {
        let mark = self.memory.held();
        let literals = rules.iter().map(|rule| rule.body.len() + rule.head.len());
        let literals = literals.fold(0, usize::saturating_add);
        let readers = map_bytes::<((Sign, SymbolId), Vec<usize>)>(literals)
            .saturating_add(lists_bytes::<usize>(literals, literals))
            .saturating_add(map_bytes::<(Sign, SymbolId)>(literals))
            .saturating_add(lists_bytes::<(Sign, SymbolId)>(1, literals));
        if self.work(readers).is_err() || self.reserve(literals as u64).is_err() {
            return;
        }
        let node = |atom: &SignedAtom| (atom.sign, atom.relation);
        let mut readers: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (place, rule) in rules.iter().enumerate() {
            for literal in &rule.body {
                readers.entry(node(literal)).or_default().push(place);
            }
        }
        for &(clause, place) in building {
            let Some(rule) = rules.get(place) else {
                continue;
            };
            let mut open: Vec<_> = rule.head.iter().map(node).collect();
            let mut reached: BTreeSet<_> = open.iter().copied().collect();
            while let Some(relation) = open.pop() {
                for reader in readers.get(&relation).into_iter().flatten() {
                    let Some(reader) = rules.get(*reader) else {
                        continue;
                    };
                    if self.reserve(1 + reader.head.len() as u64).is_err() {
                        return;
                    }
                    let concluded = reader.head.iter().map(node);
                    open.extend(concluded.filter(|&relation| reached.insert(relation)));
                }
            }
            if rule
                .body
                .iter()
                .any(|literal| reached.contains(&node(literal)))
            {
                let path = SourcePath::root().field("rules").index(clause);
                self.report_construction(path.field("head"), ConstructionFault::Recursive);
            }
        }
        drop(readers);
        self.memory.rewind(mark, &mut *self.account);
    }

    /// The number of triple terms that the head of a rule builds. Every handle
    /// of the rule is of the store, so none is refused.
    pub(super) fn constructions(&self, rule: &Rule) -> u32 {
        constructions(&self.store, self.constructor, rule).unwrap_or(u32::MAX)
    }

    /// Reports a fault of a construction under the name of the constructor.
    pub(super) fn report_construction(&mut self, path: SourcePath, fault: ConstructionFault) {
        let Some(constructor) = self.constructor else {
            return;
        };
        let bytes = self.store.symbol_name(constructor).map_or(0, str::len) as u64;
        if self.reserve(bytes.saturating_add(1)).is_ok()
            && self.describe(path.memory().saturating_add(bytes)).is_ok()
        {
            let name = self.store.symbol_name(constructor).unwrap_or_default();
            let constructor = name.into();
            let error = TheoryError::Construction { constructor, fault };
            self.diagnostics.push(diagnostic(path, error));
        }
    }

    /// Holds what the constructor and the named triple terms add to the
    /// request of [`Compiler::naming`]: four digests for each of them, in a set
    /// and in the key, and two entries more.
    pub(super) fn naming_structures(&mut self, structures: usize) {
        let named = structures.saturating_mul(4).saturating_add(2);
        let key = key_bytes(bytes_of::<Digest>(named));
        let sets = gather_bytes::<[Digest; 4]>(structures);
        // A refusal is read where the phase ends.
        let _ = self.work(sets.saturating_add(key));
    }

    /// Adds the constructor to the key of a theory, and returns whether there
    /// is one. The list of the relations that are never derived is stated before
    /// it, also when it is empty. The caller states the list of the triple terms
    /// that have a name after it.
    pub(super) fn name_constructor(&self, key: &mut KeyWriter) -> Result<bool, TheoryError> {
        let Some(constructor) = self.constructor else {
            return Ok(false);
        };
        if self.forbidden.is_empty() {
            key.uint(0);
        }
        key.digest(&self.store.symbol_digest(constructor)?);
        Ok(true)
    }

    /// Adds the triple terms that have a name to the key of a theory.
    #[cfg(feature = "construction-exercise")]
    pub(super) fn name_structures(
        &self,
        structures: &[NamedStructure],
        key: &mut KeyWriter,
    ) -> Result<(), TheoryError> {
        let mut named = BTreeSet::new();
        for &NamedStructure { name, parts } in structures {
            let [subject, predicate, object] = parts;
            let digest = |term| self.store.digest(term);
            named.insert([
                digest(name)?,
                digest(subject)?,
                digest(predicate)?,
                digest(object)?,
            ]);
        }
        key.uint(named.len() as u64);
        for digest in named.iter().flatten() {
            key.digest(digest);
        }
        Ok(())
    }
}
