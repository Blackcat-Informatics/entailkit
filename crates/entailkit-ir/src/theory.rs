// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The immutable result of admitting a draft.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use entailkit_core::{
    Arena, Digest, Generation, Handle, HandleError, SourceRef, bytes_of, map_bytes,
};
use entailkit_terms::{SymbolId, Term, TermError, TermId, TermStore, TypeId};

use crate::draft::{Force, QueryRef, Sign};

/// A named scope of a prepared theory.
#[derive(Debug)]
pub struct Scope {
    pub(crate) name: Box<str>,
    /// The content digest of the name.
    pub(crate) digest: Digest,
}

/// The handle of a scope of a prepared theory.
pub type ScopeId = Handle<Scope>;

/// The handle of an occurrence.
pub type OccurrenceId = Handle<Occurrence>;

/// The position of an occurrence within its parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Port {
    /// The occurrence is the whole atom of a declaration.
    Root,
    /// The occurrence is the head of an application.
    Head,
    /// The occurrence is the argument at this position of an application.
    Argument(u32),
    /// The occurrence is the body of a function.
    Body,
}

/// The declaration an occurrence belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Site {
    /// A body literal of a rule, by rule and literal position.
    RuleBody {
        /// The position of the rule.
        rule: u32,
        /// The position of the literal in the body.
        literal: u32,
    },
    /// A head atom of a rule, by rule and atom position.
    RuleHead {
        /// The position of the rule.
        rule: u32,
        /// The position of the atom in the head.
        literal: u32,
    },
    /// The content of the claim at this position.
    Claim(u32),
    /// The goal of the query at this position.
    Query(u32),
}

/// One use of a term.
///
/// Two uses of one term are two occurrences with one content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Occurrence {
    /// The term used.
    pub content: TermId,
    /// The occurrence this one is a part of, or `None` for a whole atom.
    pub parent: Option<OccurrenceId>,
    /// The position within the parent.
    pub port: Port,
    /// The declaration the occurrence belongs to.
    pub site: Site,
}

/// What stands at one argument position of an atom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Operand {
    /// A constant: the term that is a declared symbol.
    Constant(TermId),
    /// A variable of the rule the atom belongs to, by its position in the
    /// variable list of the rule.
    Variable(u32),
}

/// A triple term that a constant names, by its subject, its predicate and
/// its object.
#[cfg(feature = "construction-exercise")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedStructure {
    /// The constant.
    pub name: TermId,
    /// The three constants it is made of.
    pub parts: [TermId; 3],
}

/// The parts of an argument that applies a constructor, or `None` for any
/// other argument.
pub(crate) fn constructed(
    terms: &TermStore,
    constructor: Option<SymbolId>,
    argument: TermId,
) -> Result<Option<[TermId; 3]>, TermError> {
    let Some(constructor) = constructor else {
        return Ok(None);
    };
    let Term::App { head, arguments } = terms.term(argument)? else {
        return Ok(None);
    };
    let applied = *terms.term(*head)? == Term::Const(constructor);
    let parts = <[TermId; 3]>::try_from(&**arguments).ok();
    Ok(parts.filter(|_| applied))
}

/// The number of arguments of the head of a rule that build a triple term.
pub(crate) fn constructions(
    terms: &TermStore,
    constructor: Option<SymbolId>,
    rule: &Rule,
) -> Result<u32, TermError> {
    let mut count = 0_u32;
    for atom in &rule.head {
        let Term::App { arguments, .. } = terms.term(atom.term)? else {
            continue;
        };
        if constructor.is_none() {
            continue;
        }
        for &argument in arguments {
            let built = constructed(terms, constructor, argument)?.is_some();
            count = count.saturating_add(u32::from(built));
        }
    }
    Ok(count)
}

/// An atom of a prepared theory with its sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedAtom {
    /// Whether the literal supports or opposes the atom.
    pub sign: Sign,
    /// The atom. In a rule, bound variables name the rule's variables.
    pub term: TermId,
    /// The relation symbol at the head of the atom.
    pub relation: SymbolId,
    /// The occurrence of the whole atom.
    pub occurrence: OccurrenceId,
}

/// A closed rule: for all values of its universal variables, when every
/// body literal holds, there are values of its existential variables under
/// which every head atom holds.
///
/// A rule with no existential variable has one head atom. A rule with an
/// existential variable is evaluated by a chase alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// The types of the rule's variables, outermost first. The existential
    /// variables are the last.
    pub variables: Box<[TypeId]>,
    /// The body literals in order.
    pub body: Box<[SignedAtom]>,
    /// The atoms of the head, which hold together.
    pub head: Box<[SignedAtom]>,
    /// The number of existential variables.
    pub existentials: u32,
    /// The content identity of the rule. Rules that differ only in the
    /// names of their variables have one identity.
    pub identity: Digest,
}

impl Rule {
    /// The bytes the rule boxes.
    pub(crate) fn boxed(&self) -> u64 {
        bytes_of::<TypeId>(self.variables.len())
            + bytes_of::<SignedAtom>(self.body.len() + self.head.len())
    }

    /// The head of a rule with no existential variable, or `None` for an
    /// existential rule. A rule does not know the constructor of its theory:
    /// [`PreparedTheory::definite_head`] also excludes a rule whose head
    /// builds a triple term.
    #[must_use]
    pub fn definite_head(&self) -> Option<&SignedAtom> {
        match &*self.head {
            [head] if self.existentials == 0 => Some(head),
            _ => None,
        }
    }

    /// The number of universal variables, which come before the existential
    /// ones in the variable list.
    #[must_use]
    pub fn universals(&self) -> u32 {
        let variables = u32::try_from(self.variables.len()).unwrap_or(u32::MAX);
        variables.saturating_sub(self.existentials)
    }
}

/// A claim: a source asserts or quotes content in a scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// The content of the claim.
    pub content: SignedAtom,
    /// The scope the claim holds in.
    pub scope: ScopeId,
    /// Whether the source asserts the content. A quoted claim is recorded
    /// and is not asserted.
    pub force: Force,
    /// The source of the claim.
    pub source: SourceRef,
    /// The identity of the claim: its content, scope, force and source.
    pub identity: Digest,
}

/// A query: whether an atom is supported or opposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Query {
    /// The atom asked about.
    pub goal: TermId,
    /// The relation symbol at the head of the atom.
    pub relation: SymbolId,
    /// The occurrence of the whole atom.
    pub occurrence: OccurrenceId,
}

/// An admitted theory.
///
/// A prepared theory never changes. Its snapshot identity depends on its
/// sorts, symbols, scopes, rules and claims and not on the order a draft
/// declared them in.
#[derive(Debug)]
pub struct PreparedTheory {
    pub(crate) terms: TermStore,
    pub(crate) scopes: Arena<Scope>,
    pub(crate) scope_names: BTreeMap<Box<str>, ScopeId>,
    pub(crate) rules: Vec<Rule>,
    /// The position of the first rule that creates a value.
    pub(crate) existential: Option<u32>,
    /// The position of the first rule whose head builds a triple term.
    pub(crate) constructing: Option<u32>,
    /// The symbol that builds a triple term, when one is declared.
    pub(crate) constructor: Option<SymbolId>,
    /// The constants that name a triple term, in the order of declaration.
    #[cfg(feature = "construction-exercise")]
    pub(crate) structures: Vec<NamedStructure>,
    pub(crate) claims: Vec<Claim>,
    pub(crate) queries: Vec<Query>,
    pub(crate) query_generation: Generation,
    pub(crate) occurrences: Arena<Occurrence>,
    pub(crate) snapshot: Digest,
    pub(crate) program: Digest,
    pub(crate) contract: Digest,
    pub(crate) source_units: u64,
    pub(crate) expanded_occurrences: u64,
    /// The bytes that the scopes, the rules and the claims box.
    pub(crate) boxed: u64,
}

impl PreparedTheory {
    /// The bytes the theory requests besides itself, with its maps at an
    /// upper bound.
    #[must_use]
    pub fn memory(&self) -> u64 {
        self.terms
            .memory()
            .saturating_add(self.scopes.memory())
            .saturating_add(map_bytes::<(Box<str>, ScopeId)>(self.scope_names.len()))
            .saturating_add(bytes_of::<Rule>(self.rules.capacity()))
            .saturating_add(bytes_of::<Claim>(self.claims.capacity()))
            .saturating_add(bytes_of::<Query>(self.queries.capacity()))
            .saturating_add(self.occurrences.memory())
            .saturating_add(self.boxed)
    }

    /// The identity of the theory's content.
    #[must_use]
    pub const fn snapshot(&self) -> Digest {
        self.snapshot
    }

    /// The identity of what the theory derives with: its rules and the
    /// relations it declares as never derived, each as a sorted set.
    ///
    /// The claims, the scopes and the order of the declarations leave it
    /// unchanged. A rule more, a rule less and a never-derive declaration
    /// more or less change it. So does a constructor of triple terms.
    #[must_use]
    pub const fn program(&self) -> Digest {
        self.program
    }

    /// The identity of the contract the theory was admitted under.
    #[must_use]
    pub const fn contract(&self) -> Digest {
        self.contract
    }

    /// The store that holds the theory's terms.
    #[must_use]
    pub const fn terms(&self) -> &TermStore {
        &self.terms
    }

    /// The rules in the order they were declared. A clause whose head is a
    /// conjunction with no existential variable gives one rule for each
    /// atom, in the order of the conjunction.
    #[must_use]
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// The position of the first rule that creates a value: one with an
    /// existential variable, or one whose head builds a triple term. Returns
    /// `None` when the theory has no such rule. A chase alone evaluates a
    /// theory that has one.
    #[must_use]
    pub const fn existential_rule(&self) -> Option<u32> {
        self.existential
    }

    /// The claims in the order they were declared.
    #[must_use]
    pub fn claims(&self) -> &[Claim] {
        &self.claims
    }

    /// The query a draft handle names.
    ///
    /// # Errors
    ///
    /// Returns [`HandleError::ForeignGeneration`] for a handle of a draft
    /// other than the one this theory was prepared from, and
    /// [`HandleError::OutOfRange`] for a query declared after preparation.
    pub fn query(&self, reference: QueryRef) -> Result<&Query, HandleError> {
        if reference.generation() != self.query_generation {
            return Err(HandleError::ForeignGeneration {
                expected: self.query_generation,
                found: reference.generation(),
            });
        }
        usize::try_from(reference.index())
            .ok()
            .and_then(|position| self.queries.get(position))
            .ok_or(HandleError::OutOfRange {
                index: reference.index(),
                length: u32::try_from(self.queries.len()).unwrap_or(u32::MAX),
            })
    }

    /// The scope of a name, or `None` when the theory declares no such
    /// scope.
    #[must_use]
    pub fn scope(&self, name: &str) -> Option<ScopeId> {
        self.scope_names.get(name).copied()
    }

    /// The name of a scope.
    ///
    /// # Errors
    ///
    /// Returns a [`HandleError`] for a handle of another theory.
    pub fn scope_name(&self, scope: ScopeId) -> Result<&str, HandleError> {
        Ok(&self.scopes.get(scope)?.name)
    }

    /// The digest of the name of a scope.
    ///
    /// # Errors
    ///
    /// Returns a [`HandleError`] for a handle of another theory.
    pub fn scope_digest(&self, scope: ScopeId) -> Result<Digest, HandleError> {
        Ok(self.scopes.get(scope)?.digest)
    }

    /// One occurrence.
    ///
    /// # Errors
    ///
    /// Returns a [`HandleError`] for a handle of another theory.
    pub fn occurrence(&self, occurrence: OccurrenceId) -> Result<&Occurrence, HandleError> {
        self.occurrences.get(occurrence)
    }

    /// Every occurrence with its handle. A parent comes before its parts,
    /// and the parts of one parent come in port order.
    pub fn occurrences(&self) -> impl Iterator<Item = (OccurrenceId, &Occurrence)> {
        self.occurrences.iter()
    }

    /// The arguments of an atom in order. A term that is not an application
    /// has none.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another theory.
    pub fn arguments(&self, atom: TermId) -> Result<&[TermId], TermError> {
        Ok(match self.terms.term(atom)? {
            Term::App { arguments, .. } => arguments,
            _ => &[],
        })
    }

    /// Reads one argument of an atom that belongs to a declaration with
    /// `variables` variables: a rule has those of its variable list, and a
    /// claim or a query has none.
    ///
    /// Returns `None` for an argument that is neither a constant nor one of
    /// those variables: an application, a function or a variable that no
    /// rule binds.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another theory.
    pub fn operand(&self, argument: TermId, variables: u32) -> Result<Option<Operand>, TermError> {
        Ok(match self.terms.term(argument)? {
            Term::Const(_) => Some(Operand::Constant(argument)),
            Term::Bound { index, .. } if *index < variables => {
                Some(Operand::Variable(variables - 1 - index))
            }
            _ => None,
        })
    }

    /// The position of the first rule whose head builds a triple term, or
    /// `None` when the theory has no such rule.
    #[must_use]
    pub const fn constructing_rule(&self) -> Option<u32> {
        self.constructing
    }

    /// The number of arguments of the head of a rule of this theory that build
    /// a triple term. A chase alone evaluates a rule that has one. The number
    /// is zero for every rule of a theory with no
    /// [`constructor`](crate::TheoryDraft::constructor).
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a rule of another theory.
    pub fn constructions(&self, rule: &Rule) -> Result<u32, TermError> {
        constructions(&self.terms, self.constructor, rule)
    }

    /// The head of a rule of this theory that creates no value: one with
    /// neither an existential variable nor a triple term that its head
    /// builds. Returns `None` for a rule that creates a value, and for a rule
    /// of another theory, whose head this theory cannot read.
    #[must_use]
    pub fn definite_head<'r>(&self, rule: &'r Rule) -> Option<&'r SignedAtom> {
        let head = rule.definite_head()?;
        matches!(self.constructions(rule), Ok(0)).then_some(head)
    }

    /// Reads the subject, the predicate and the object of an argument that
    /// builds a triple term in the head of a rule with `variables`
    /// variables. Returns `None` for any other argument.
    ///
    /// Every variable of a part is existential or one that the body of the
    /// rule uses, and no conclusion of the rule reaches its own body.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another theory.
    pub fn construction(
        &self,
        argument: TermId,
        variables: u32,
    ) -> Result<Option<[Operand; 3]>, TermError> {
        let Some(parts) = constructed(&self.terms, self.constructor, argument)? else {
            return Ok(None);
        };
        let [subject, predicate, object] = parts;
        let read = |part| self.operand(part, variables);
        Ok(match (read(subject)?, read(predicate)?, read(object)?) {
            (Some(subject), Some(predicate), Some(object)) => Some([subject, predicate, object]),
            _ => None,
        })
    }

    /// The constants that name a triple term, in the order they were
    /// declared. No constant and no triple term is listed twice. A part that
    /// names a triple term itself is listed before the whole, so no triple
    /// term is a part of itself.
    #[cfg(feature = "construction-exercise")]
    #[must_use]
    pub fn structures(&self) -> &[NamedStructure] {
        &self.structures
    }

    /// The size, in source units, of the draft the theory was admitted
    /// from: its declarations, the entries of the lists they hold and the
    /// bytes of its names and source references.
    #[must_use]
    pub const fn source_units(&self) -> u64 {
        self.source_units
    }

    /// The number of term occurrences the rules, claims and queries expand
    /// to.
    #[must_use]
    pub const fn expanded_occurrences(&self) -> u64 {
        self.expanded_occurrences
    }
}
