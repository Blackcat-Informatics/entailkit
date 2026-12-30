// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Closed first-order sentences with the finite structure they are read in.
//!
//! A caller states the structure and the sentences in a [`FiniteInput`].
//! Every part names another by its position. [`Structure::read`] checks the
//! whole and is the only way to a [`Structure`].

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::fmt;

use entailkit_contract::ResourceEnvelope;
use entailkit_core::{
    Account, Bound, Diagnostic, Digest, Domain, KeySink, KeyWriter, Kind, Scratch, Segment, Sha256,
    SourcePath, bytes_of, count, gather_bytes, map_bytes,
};
use thin_rust_error::{ErrorValue, StructuredError};

/// The layout of the key of a structure in the domain of a theory, whose
/// version 1 is that of a prepared theory.
const STRUCTURE: u8 = 2;
/// The layout of the key of a sentence in the domain of a term, whose
/// version 1 is that of a stored term.
const SENTENCE: u8 = 2;

/// A sort with its finite domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carrier<'a> {
    /// The name of the sort.
    pub name: &'a str,
    /// The number of elements, which are the numbers below it.
    pub size: u32,
}

/// A name of an element. Two names can denote one element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name<'a> {
    /// The name.
    pub name: &'a str,
    /// The position of its sort.
    pub sort: u32,
    /// The element it denotes, or `None` when the source gives none, which
    /// is refused.
    pub denotes: Option<u32>,
}

/// A relation with its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relation<'a> {
    /// The name.
    pub name: &'a str,
    /// The positions of the sorts of its arguments, in order.
    pub arguments: &'a [u32],
    /// The tuples it holds of. It holds of no other tuple. An empty list is
    /// an empty relation. `None` states that the source gives no extension,
    /// which is refused.
    pub extension: Option<&'a [&'a [u32]]>,
}

/// A variable. Two variables with one name are two variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Variable<'a> {
    /// The name.
    pub name: &'a str,
    /// The position of its sort.
    pub sort: u32,
}

/// An argument of an atom or a side of an equation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Argument {
    /// The variable at a position.
    Variable(u32),
    /// The name at a position.
    Name(u32),
}

/// A formula. It names each of its parts by position, and a part stands
/// before every formula that uses it. Several formulas can share a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formula<'a> {
    /// A relation holds of a tuple.
    Atom {
        /// The position of the relation.
        relation: u32,
        /// The arguments, in order.
        arguments: &'a [Argument],
    },
    /// Two arguments of one sort are one element.
    Equal(Argument, Argument),
    /// The part is false.
    Not(u32),
    /// Every part is true. With no part it is true.
    And(&'a [u32]),
    /// Some part is true. With no part it is false.
    Or(&'a [u32]),
    /// The first part is false or the second is true.
    Implies(u32, u32),
    /// Both parts are true or both are false.
    Iff(u32, u32),
    /// The body is true for each element of the sort of the variable. An
    /// inner binder of the same variable takes precedence.
    ForAll {
        /// The position of the variable.
        variable: u32,
        /// The position of the body.
        body: u32,
    },
    /// The body is true for some element of the sort of the variable.
    Exists {
        /// The position of the variable.
        variable: u32,
        /// The position of the body.
        body: u32,
    },
}

/// A finite structure and sentences over its signature, before any check.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FiniteInput<'a> {
    /// The sorts with their domains.
    pub carriers: &'a [Carrier<'a>],
    /// The names of elements.
    pub names: &'a [Name<'a>],
    /// The relations.
    pub relations: &'a [Relation<'a>],
    /// The function symbols the source uses. The fragment has none, so each
    /// is refused by its name.
    pub functions: &'a [&'a str],
    /// The defined symbols the source uses without expanding them. The
    /// fragment has none, so each is refused by its name.
    pub definitions: &'a [&'a str],
    /// The variables.
    pub variables: &'a [Variable<'a>],
    /// The formulas, each after its parts.
    pub formulas: &'a [Formula<'a>],
    /// The positions of the formulas to evaluate, each a closed formula.
    pub sentences: &'a [u32],
}

/// Why an input is no finite structure with sentences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FiniteFault {
    /// Two sorts, two names or two relations have one name.
    Repeated {
        /// The name.
        name: Box<str>,
    },
    /// The domain of a sort is empty.
    EmptyDomain,
    /// A position names no declaration, or a formula names a part that does
    /// not stand before it.
    Position,
    /// The source gives a name no element or a relation no extension.
    Uninterpreted {
        /// The name or the relation.
        name: Box<str>,
    },
    /// An element is outside the domain of its sort.
    Element {
        /// The number of elements of the sort.
        size: u32,
        /// The element given.
        given: u32,
    },
    /// A tuple or an atom has the wrong number of arguments.
    WrongArity {
        /// The number of arguments of the relation.
        accepted: u32,
        /// The number given.
        given: u32,
    },
    /// An argument has another sort than its place.
    IllSorted,
    /// A sentence uses a variable that no quantifier around it binds.
    FreeVariable {
        /// The name of the variable.
        name: Box<str>,
    },
    /// The source uses a function symbol.
    Function {
        /// The symbol.
        name: Box<str>,
    },
    /// The source uses a defined symbol that it does not expand.
    Definition {
        /// The symbol.
        name: Box<str>,
    },
    /// A ceiling on the size of the input was reached.
    CeilingReached,
}

impl FiniteFault {
    /// The class of diagnostic this cause belongs to.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Function { .. } | Self::Definition { .. } => Kind::Unsupported,
            Self::CeilingReached => Kind::LimitExceeded,
            Self::Repeated { .. }
            | Self::EmptyDomain
            | Self::Position
            | Self::Uninterpreted { .. }
            | Self::Element { .. }
            | Self::WrongArity { .. }
            | Self::IllSorted
            | Self::FreeVariable { .. } => Kind::InvalidInput,
        }
    }
}

impl fmt::Display for FiniteFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Repeated { name } => write!(formatter, "`{name}` is declared twice"),
            Self::EmptyDomain => formatter.write_str("the domain of the sort is empty"),
            Self::Position => formatter.write_str("the position names no earlier declaration"),
            Self::Uninterpreted { name } => write!(formatter, "`{name}` has no interpretation"),
            Self::Element { size, given } => {
                write!(formatter, "element {given} is outside a domain of {size}")
            }
            Self::WrongArity { accepted, given } => write!(
                formatter,
                "{given} arguments given where {accepted} are accepted"
            ),
            Self::IllSorted => formatter.write_str("argument has the wrong sort"),
            Self::FreeVariable { name } => write!(formatter, "variable `{name}` is free"),
            Self::Function { name } => {
                write!(formatter, "function `{name}` is outside the fragment")
            }
            Self::Definition { name } => {
                write!(formatter, "definition `{name}` is outside the fragment")
            }
            Self::CeilingReached => formatter.write_str("resource ceiling reached"),
        }
    }
}

impl core::error::Error for FiniteFault {}

impl StructuredError for FiniteFault {
    thin_rust_error::error_visit! {
        Repeated { name } => "finite-fault-repeated" { "name" => Identifier(name) },
        EmptyDomain => "finite-fault-empty-domain" {},
        Position => "finite-fault-position" {},
        Uninterpreted { name } => "finite-fault-uninterpreted" { "name" => Identifier(name) },
        Element { size, given } => "finite-fault-element" {
            "size" => Unsigned(u128::from(*size)),
            "given" => Unsigned(u128::from(*given)),
        },
        WrongArity { accepted, given } => "finite-fault-wrong-arity" {
            "accepted" => Unsigned(u128::from(*accepted)),
            "given" => Unsigned(u128::from(*given)),
        },
        IllSorted => "finite-fault-ill-sorted" {},
        FreeVariable { name } => "finite-fault-free-variable" { "name" => Identifier(name) },
        Function { name } => "finite-fault-function" { "name" => Identifier(name) },
        Definition { name } => "finite-fault-definition" { "name" => Identifier(name) },
        CeilingReached => "finite-fault-ceiling-reached" {},
    }
}

/// Why an input gave no structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unstructured<S> {
    /// The input is at fault or passes a ceiling on its size.
    Faults(Vec<Diagnostic<FiniteFault>>),
    /// The account refused, which says nothing about the input.
    Stopped(S),
}

impl<S: fmt::Display> fmt::Display for Unstructured<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped(stop) => stop.fmt(formatter),
            Self::Faults(faults) => {
                write!(
                    formatter,
                    "the finite structure has {} faults",
                    faults.len()
                )
            }
        }
    }
}

impl<S: fmt::Debug + fmt::Display> core::error::Error for Unstructured<S> {}

impl<S: StructuredError> StructuredError for Unstructured<S> {
    thin_rust_error::error_visit! {
        Stopped(stop) => "unstructured-stopped" { "cause" => Cause(stop) },
        Faults(diagnostics) => "unstructured-faults" {
            "diagnostics" => List(diagnostics.iter().map(|fault| ErrorValue::Cause(fault))),
        },
    }
}

/// An admitted finite structure with the sentences to evaluate in it.
///
/// Every domain is finite and nonempty, every name denotes an element, every
/// relation has an extension, every formula is well sorted and every
/// sentence is closed. A position in the input stays the position of the
/// same part here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure<'a> {
    input: FiniteInput<'a>,
    tables: Vec<BTreeSet<&'a [u32]>>,
    identity: Digest,
    sentences: Vec<Digest>,
    source_units: u64,
    expanded_occurrences: u64,
}

impl<'a> Structure<'a> {
    /// Checks an input.
    ///
    /// A source unit is one declaration, one entry of a list or one byte of
    /// a name, and `ceilings.source_units` bounds their number.
    /// `ceilings.expanded_occurrences` bounds the formulas of the sentences,
    /// with a shared part counted once for each place it stands in. Each
    /// step of the check is spent on the account before it is taken, and the
    /// structure is held there as memory at [`Structure::memory`].
    ///
    /// # Errors
    ///
    /// Returns [`Unstructured::Faults`] with a diagnostic for each fault,
    /// and [`Unstructured::Stopped`] when the account refuses. The path of a
    /// diagnostic names a list of [`FiniteInput`], a position in it and the
    /// part at fault. The sentences are read only when nothing before them
    /// is at fault, and nothing is read after a ceiling is passed.
    pub fn read<A: Account + ?Sized>(
        input: FiniteInput<'a>,
        ceilings: &ResourceEnvelope,
        account: &mut A,
    ) -> Result<Self, Unstructured<A::Stop>> {
        let mut reader = Reader {
            input,
            account,
            memory: Scratch::default(),
            faults: Vec::new(),
            units: 0,
            ceilings: *ceilings,
        };
        let read = reader.whole();
        match read {
            Ok(structure) if reader.faults.is_empty() => {
                reader.memory.keep(0, structure.memory(), reader.account);
                Ok(structure)
            }
            Ok(_) | Err(End::Faulty) => Err(Unstructured::Faults(reader.faults)),
            Err(End::Stopped(stop)) => Err(Unstructured::Stopped(stop)),
        }
    }

    /// The input the structure was read from.
    #[must_use]
    pub const fn input(&self) -> &FiniteInput<'a> {
        &self.input
    }

    /// The identity of the interpretation: the sorts with their sizes, the
    /// names with their elements and the relations with their tuples. The
    /// order of the declarations and of the tuples does not change it, and
    /// it does not cover a sentence.
    #[must_use]
    pub const fn identity(&self) -> Digest {
        self.identity
    }

    /// The identities of the sentences, in the order of
    /// [`FiniteInput::sentences`]. The names of the variables and the
    /// sharing of parts do not change one. A sentence keeps its identity in
    /// another structure with the same signature.
    #[must_use]
    pub fn sentences(&self) -> &[Digest] {
        &self.sentences
    }

    /// The source units of the input, as [`Structure::read`] counts them.
    #[must_use]
    pub const fn source_units(&self) -> u64 {
        self.source_units
    }

    /// The formulas of the sentences, with a shared part counted once for
    /// each place it stands in.
    #[must_use]
    pub const fn expanded_occurrences(&self) -> u64 {
        self.expanded_occurrences
    }

    /// The formula at a position.
    ///
    /// # Panics
    ///
    /// Panics for a position that is not one of a formula of this structure.
    #[must_use]
    pub fn formula(&self, position: u32) -> Formula<'a> {
        self.input.formulas[position as usize]
    }

    /// The number of elements that a variable ranges over, which is at least
    /// one.
    ///
    /// # Panics
    ///
    /// Panics for a position that is not one of a variable of this
    /// structure.
    #[must_use]
    pub fn range(&self, variable: u32) -> u32 {
        let sort = self.input.variables[variable as usize].sort;
        self.input.carriers[sort as usize].size
    }

    /// Whether a relation holds of a tuple of elements.
    ///
    /// # Panics
    ///
    /// Panics for a position that is not one of a relation of this
    /// structure.
    #[must_use]
    pub fn holds(&self, relation: u32, tuple: &[u32]) -> bool {
        self.tables[relation as usize].contains(tuple)
    }

    /// The bytes the structure requests besides itself and what it borrows.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let tables = self
            .tables
            .iter()
            .map(|rows| map_bytes::<&[u32]>(rows.len()));
        tables
            .fold(0, u64::saturating_add)
            .saturating_add(bytes_of::<BTreeSet<&[u32]>>(self.tables.capacity()))
            .saturating_add(bytes_of::<Digest>(self.sentences.capacity()))
    }
}

/// Why a reading ended before its last part.
enum End<S> {
    /// The faults are in the list of the reader.
    Faulty,
    Stopped(S),
}

/// One place of the input.
type Place = (&'static str, usize);

/// A part of a formula with the name of its field and, in a list, its
/// position.
type Part = (&'static str, Option<usize>, u32);

/// The check of one input.
struct Reader<'r, 'a, A: Account + ?Sized> {
    input: FiniteInput<'a>,
    account: &'r mut A,
    memory: Scratch,
    faults: Vec<Diagnostic<FiniteFault>>,
    units: u64,
    ceilings: ResourceEnvelope,
}

/// The parts of a formula, in order.
fn parts<'a>(formula: Formula<'a>) -> impl DoubleEndedIterator<Item = Part> + 'a {
    let (list, named): (&'a [u32], [Option<Part>; 2]) = match formula {
        Formula::Atom { .. } | Formula::Equal(..) => (&[], [None, None]),
        Formula::And(parts) | Formula::Or(parts) => (parts, [None, None]),
        Formula::Not(part) => (&[], [Some(("part", None, part)), None]),
        Formula::Implies(first, second) | Formula::Iff(first, second) => (
            &[],
            [Some(("first", None, first)), Some(("second", None, second))],
        ),
        Formula::ForAll { body, .. } | Formula::Exists { body, .. } => {
            (&[], [Some(("body", None, body)), None])
        }
    };
    let list = list.iter().enumerate();
    list.map(|(at, &part)| ("parts", Some(at), part))
        .chain(named.into_iter().flatten())
}

/// The arguments of a formula, in order.
fn arguments<'a>(formula: &Formula<'a>) -> impl Iterator<Item = Argument> + 'a {
    let (list, pair): (&'a [Argument], [Option<Argument>; 2]) = match *formula {
        Formula::Atom { arguments, .. } => (arguments, [None, None]),
        Formula::Equal(first, second) => (&[], [Some(first), Some(second)]),
        _ => (&[], [None, None]),
    };
    list.iter().copied().chain(pair.into_iter().flatten())
}

fn path((list, at): Place) -> SourcePath {
    SourcePath::root().field(list).index(count(at))
}

impl<'a, A: Account + ?Sized> Reader<'_, 'a, A> {
    fn spend(&mut self, steps: usize) -> Result<(), End<A::Stop>> {
        self.account.spend(steps as u64).map_err(End::Stopped)
    }

    fn hold(&mut self, bytes: u64) -> Result<(), End<A::Stop>> {
        let held = self.memory.hold(bytes, self.account);
        held.map_err(End::Stopped)
    }

    /// Records a fault and holds its path. A name it carries is held before.
    fn fault(&mut self, path: SourcePath, cause: FiniteFault) -> Result<(), End<A::Stop>> {
        self.spend(1)?;
        self.hold(path.memory())?;
        let grown = self.memory.grow(&mut self.faults, 1, self.account);
        grown.map_err(End::Stopped)?;
        let diagnostic = Diagnostic::new(cause.kind(), path, cause);
        self.faults.push(diagnostic);
        Ok(())
    }

    /// Records a fault that carries a name of the input.
    fn named(
        &mut self,
        path: SourcePath,
        name: &str,
        cause: impl FnOnce(Box<str>) -> FiniteFault,
    ) -> Result<(), End<A::Stop>> {
        self.hold(name.len() as u64)?;
        self.fault(path, cause(name.into()))
    }

    /// Ends the reading at a ceiling on the size of the input.
    fn within(
        &mut self,
        name: &'static str,
        limit: u64,
        observed: u64,
    ) -> Result<(), End<A::Stop>> {
        if observed <= limit {
            return Ok(());
        }
        let bound = Bound {
            name,
            limit,
            observed,
        };
        self.fault(SourcePath::root(), FiniteFault::CeilingReached)?;
        if let Some(last) = self.faults.pop() {
            self.faults.push(last.with_bound(bound));
        }
        Err(End::Faulty)
    }

    /// Counts source units and spends a step for each.
    fn units(&mut self, more: usize) -> Result<(), End<A::Stop>> {
        self.units = self.units.saturating_add(more as u64);
        self.within("source_units", self.ceilings.source_units, self.units)?;
        self.spend(more)
    }

    fn whole(&mut self) -> Result<Structure<'a>, End<A::Stop>> {
        // The path of the fault in progress, before it is recorded.
        self.hold(bytes_of::<Segment>(16))?;
        let input = self.input;
        self.distinct("carriers", input.carriers.iter().map(|sort| sort.name))?;
        self.distinct("names", input.names.iter().map(|name| name.name))?;
        self.distinct("relations", input.relations.iter().map(|each| each.name))?;
        for (at, sort) in input.carriers.iter().enumerate() {
            if sort.size == 0 {
                self.fault(
                    path(("carriers", at)).field("size"),
                    FiniteFault::EmptyDomain,
                )?;
            }
        }
        self.outside()?;
        self.names()?;
        for (at, variable) in input.variables.iter().enumerate() {
            self.units(variable.name.len().saturating_add(1))?;
            self.sort(variable.sort, path(("variables", at)).field("sort"))?;
        }
        let tables = self.tables()?;
        for (at, &formula) in input.formulas.iter().enumerate() {
            self.formula(at, formula)?;
        }
        self.units(input.sentences.len())?;
        for (at, &sentence) in input.sentences.iter().enumerate() {
            if sentence as usize >= input.formulas.len() {
                self.fault(path(("sentences", at)), FiniteFault::Position)?;
            }
        }
        if !self.faults.is_empty() {
            return Err(End::Faulty);
        }
        let identity = self.interpretation(&tables)?;
        let (sentences, expanded_occurrences) = self.sentences()?;
        Ok(Structure {
            input,
            tables,
            identity,
            sentences,
            source_units: self.units,
            expanded_occurrences,
        })
    }

    /// Checks that no two declarations of a list have one name.
    fn distinct(
        &mut self,
        list: &'static str,
        names: impl ExactSizeIterator<Item = &'a str>,
    ) -> Result<(), End<A::Stop>> {
        let mark = self.memory.held();
        self.hold(map_bytes::<&str>(names.len()))?;
        let mut seen = BTreeSet::new();
        let mut repeated = false;
        for (at, name) in names.enumerate() {
            self.units(name.len().saturating_add(1))?;
            if !seen.insert(name) {
                repeated = true;
                self.named(path((list, at)).field("name"), name, |name| {
                    FiniteFault::Repeated { name }
                })?;
            }
        }
        if !repeated {
            self.memory.rewind(mark, self.account);
        }
        Ok(())
    }

    /// Refuses each symbol that the fragment has no form for.
    fn outside(&mut self) -> Result<(), End<A::Stop>> {
        for (at, name) in self.input.functions.iter().enumerate() {
            self.units(name.len().saturating_add(1))?;
            self.named(path(("functions", at)), name, |name| {
                FiniteFault::Function { name }
            })?;
        }
        for (at, name) in self.input.definitions.iter().enumerate() {
            self.units(name.len().saturating_add(1))?;
            self.named(path(("definitions", at)), name, |name| {
                FiniteFault::Definition { name }
            })?;
        }
        Ok(())
    }

    /// The size of the sort at a position, or `None` with a fault.
    fn sort(&mut self, sort: u32, path: SourcePath) -> Result<Option<u32>, End<A::Stop>> {
        let carrier = self.input.carriers.get(sort as usize);
        if carrier.is_none() {
            self.fault(path, FiniteFault::Position)?;
        }
        Ok(carrier.map(|carrier| carrier.size))
    }

    fn names(&mut self) -> Result<(), End<A::Stop>> {
        for (at, name) in self.input.names.iter().enumerate() {
            let place = || path(("names", at));
            let size = self.sort(name.sort, place().field("sort"))?;
            match (name.denotes, size) {
                (None, _) => self.named(place().field("denotes"), name.name, |name| {
                    FiniteFault::Uninterpreted { name }
                })?,
                (Some(given), Some(size)) if given >= size => self.fault(
                    place().field("denotes"),
                    FiniteFault::Element { size, given },
                )?,
                (Some(_), _) => {}
            }
        }
        Ok(())
    }

    /// Checks each extension and lists it for lookups.
    fn tables(&mut self) -> Result<Vec<BTreeSet<&'a [u32]>>, End<A::Stop>> {
        let relations = self.input.relations;
        self.hold(bytes_of::<BTreeSet<&[u32]>>(relations.len()))?;
        let mut tables = Vec::with_capacity(relations.len());
        for (at, relation) in relations.iter().enumerate() {
            let place = || path(("relations", at));
            self.units(relation.arguments.len())?;
            for (position, &sort) in relation.arguments.iter().enumerate() {
                let place = place().field("arguments").index(count(position));
                self.sort(sort, place)?;
            }
            let mut rows = BTreeSet::new();
            let Some(extension) = relation.extension else {
                self.named(place().field("extension"), relation.name, |name| {
                    FiniteFault::Uninterpreted { name }
                })?;
                continue;
            };
            self.hold(map_bytes::<&[u32]>(extension.len()))?;
            for (row, &tuple) in extension.iter().enumerate() {
                self.units(tuple.len().saturating_add(1))?;
                let place = || place().field("extension").index(count(row));
                if tuple.len() != relation.arguments.len() {
                    let (accepted, given) = (count(relation.arguments.len()), count(tuple.len()));
                    self.fault(place(), FiniteFault::WrongArity { accepted, given })?;
                    continue;
                }
                for (position, (&given, &sort)) in tuple.iter().zip(relation.arguments).enumerate()
                {
                    match self.input.carriers.get(sort as usize) {
                        Some(&Carrier { size, .. }) if given >= size => self.fault(
                            place().index(count(position)),
                            FiniteFault::Element { size, given },
                        )?,
                        _ => {}
                    }
                }
                rows.insert(tuple);
            }
            tables.push(rows);
        }
        Ok(tables)
    }

    /// The sort of an argument, or `None` with a fault.
    fn argument(
        &mut self,
        argument: Argument,
        path: SourcePath,
    ) -> Result<Option<u32>, End<A::Stop>> {
        let sort = match argument {
            Argument::Variable(at) => self.input.variables.get(at as usize).map(|each| each.sort),
            Argument::Name(at) => self.input.names.get(at as usize).map(|each| each.sort),
        };
        if sort.is_none() {
            self.fault(path, FiniteFault::Position)?;
        }
        Ok(sort)
    }

    /// Checks one formula against the signature and its parts.
    fn formula(&mut self, at: usize, formula: Formula<'a>) -> Result<(), End<A::Stop>> {
        let place = || path(("formulas", at));
        let listed = parts(formula).count() + arguments(&formula).count();
        self.units(listed.saturating_add(1))?;
        for (field, position, part) in parts(formula) {
            if part as usize >= at {
                let mut place = place().field(field);
                if let Some(position) = position {
                    place = place.index(count(position));
                }
                self.fault(place, FiniteFault::Position)?;
            }
        }
        match formula {
            Formula::Atom {
                relation,
                arguments,
            } => {
                let Some(relation) = self.input.relations.get(relation as usize) else {
                    return self.fault(place().field("relation"), FiniteFault::Position);
                };
                if arguments.len() != relation.arguments.len() {
                    let accepted = count(relation.arguments.len());
                    let given = count(arguments.len());
                    let fault = FiniteFault::WrongArity { accepted, given };
                    return self.fault(place().field("arguments"), fault);
                }
                let pairs = arguments.iter().zip(relation.arguments);
                for (position, (&argument, &expected)) in pairs.enumerate() {
                    let place = || place().field("arguments").index(count(position));
                    let sort = self.argument(argument, place())?;
                    if sort.is_some_and(|sort| sort != expected) {
                        self.fault(place(), FiniteFault::IllSorted)?;
                    }
                }
            }
            Formula::Equal(first, second) => {
                let first = self.argument(first, place().field("first"))?;
                let second = self.argument(second, place().field("second"))?;
                if let (Some(first), Some(second)) = (first, second)
                    && first != second
                {
                    self.fault(place().field("second"), FiniteFault::IllSorted)?;
                }
            }
            Formula::ForAll { variable, .. } | Formula::Exists { variable, .. } => {
                if variable as usize >= self.input.variables.len() {
                    self.fault(place().field("variable"), FiniteFault::Position)?;
                }
            }
            Formula::Not(_)
            | Formula::And(_)
            | Formula::Or(_)
            | Formula::Implies(..)
            | Formula::Iff(..) => {}
        }
        Ok(())
    }

    /// The identity of the interpretation, over its parts in the order of
    /// their names.
    fn interpretation(&mut self, tables: &[BTreeSet<&'a [u32]>]) -> Result<Digest, End<A::Stop>> {
        let input = self.input;
        let mark = self.memory.held();
        let declared = [input.carriers.len(), input.names.len(), tables.len()];
        let declared = declared.into_iter().fold(0, usize::saturating_add);
        self.hold(gather_bytes::<(&str, usize)>(declared))?;
        let entries = tables.iter().zip(input.relations).map(|(rows, relation)| {
            let width = relation.arguments.len().saturating_add(1);
            rows.len().saturating_mul(width).saturating_add(width)
        });
        let entries = entries.fold(declared, usize::saturating_add);
        let sort = |at: u32| input.carriers[at as usize].name;
        let sorts = input.relations.iter().flat_map(|each| each.arguments);
        let sorts = sorts
            .copied()
            .chain(input.names.iter().map(|name| name.sort));
        let written = sorts.fold(0, |sum: usize, at| sum.saturating_add(sort(at).len()));
        self.spend(entries.saturating_add(written / 64))?;
        let mut key = KeyWriter::digesting(Domain::Theory, STRUCTURE);
        key.uint(input.carriers.len() as u64);
        let sizes: BTreeMap<_, _> = input.carriers.iter().map(|it| (it.name, it.size)).collect();
        for (name, size) in sizes {
            key.text(name).uint(u64::from(size));
        }
        key.uint(input.names.len() as u64);
        let names: BTreeMap<_, _> = input.names.iter().map(|each| (each.name, each)).collect();
        for (text, name) in names {
            // An admitted name denotes an element.
            let element = name.denotes.map_or(0, |element| u64::from(element) + 1);
            key.text(text).text(sort(name.sort)).uint(element);
        }
        key.uint(tables.len() as u64);
        let relations = input.relations.iter().zip(tables);
        let relations: BTreeMap<_, _> = relations.map(|(it, rows)| (it.name, (it, rows))).collect();
        for (name, (relation, rows)) in relations {
            key.text(name).uint(relation.arguments.len() as u64);
            for &at in relation.arguments {
                key.text(sort(at));
            }
            key.uint(rows.len() as u64);
            for &element in rows.iter().copied().flatten() {
                key.uint(u64::from(element));
            }
        }
        self.memory.rewind(mark, self.account);
        Ok(key.sum())
    }

    /// Checks that each sentence is closed, names it and counts the formulas
    /// of all of them.
    fn sentences(&mut self) -> Result<(Vec<Digest>, u64), End<A::Stop>> {
        let sentences = self.input.sentences;
        self.hold(bytes_of::<Digest>(sentences.len()))?;
        let mark = self.memory.held();
        let variables = self.input.variables.len();
        self.hold(bytes_of::<Option<u32>>(variables))?;
        let mut walk = Walk {
            levels: alloc::vec![None; variables],
            depth: 0,
            stack: Vec::new(),
            occurrences: 0,
        };
        let mut identities = Vec::with_capacity(sentences.len());
        for &sentence in sentences {
            identities.push(self.sentence(sentence, &mut walk)?);
        }
        if self.faults.is_empty() {
            self.memory.rewind(mark, self.account);
        }
        Ok((identities, walk.occurrences))
    }

    /// The identity of one sentence, over its formulas as a tree.
    fn sentence(&mut self, sentence: u32, walk: &mut Walk) -> Result<Digest, End<A::Stop>> {
        let mut key = KeyWriter::digesting(Domain::Term, SENTENCE);
        walk.stack.clear();
        self.push(walk, Visit::Formula(sentence))?;
        while let Some(visit) = walk.stack.pop() {
            let at = match visit {
                Visit::Leave { variable, outer } => {
                    walk.levels[variable as usize] = outer;
                    walk.depth -= 1;
                    continue;
                }
                Visit::Formula(formula) => formula,
            };
            walk.occurrences = walk.occurrences.saturating_add(1);
            let limit = self.ceilings.expanded_occurrences;
            self.within("expanded_occurrences", limit, walk.occurrences)?;
            let formula = self.input.formulas[at as usize];
            self.spend(1 + arguments(&formula).count() + self.lines(&formula))?;
            self.head(&mut key, &formula);
            for (position, argument) in arguments(&formula).enumerate() {
                if let Err(variable) = self.operand(&mut key, argument, walk) {
                    let place = path(("formulas", at as usize));
                    let place = match (formula, position) {
                        (Formula::Equal(..), 0) => place.field("first"),
                        (Formula::Equal(..), _) => place.field("second"),
                        _ => place.field("arguments").index(count(position)),
                    };
                    let name = self.input.variables[variable as usize].name;
                    self.named(place, name, |name| FiniteFault::FreeVariable { name })?;
                }
            }
            if let Formula::ForAll { variable, .. } | Formula::Exists { variable, .. } = formula {
                let level = &mut walk.levels[variable as usize];
                let outer = level.replace(walk.depth);
                walk.depth += 1;
                self.push(walk, Visit::Leave { variable, outer })?;
            }
            for (_, _, part) in parts(formula).rev() {
                self.push(walk, Visit::Formula(part))?;
            }
        }
        Ok(key.sum())
    }

    fn push(&mut self, walk: &mut Walk, visit: Visit) -> Result<(), End<A::Stop>> {
        let grown = self.memory.grow(&mut walk.stack, 1, self.account);
        grown.map_err(End::Stopped)?;
        walk.stack.push(visit);
        Ok(())
    }

    /// The lines of 64 bytes in the names that the key of a formula holds.
    fn lines(&self, formula: &Formula<'a>) -> usize {
        let sort = |at: u32| self.input.carriers[at as usize].name.len();
        let of = |variable: u32| sort(self.input.variables[variable as usize].sort);
        let own = match *formula {
            Formula::Atom { relation, .. } => self.input.relations[relation as usize].name.len(),
            Formula::ForAll { variable, .. } | Formula::Exists { variable, .. } => of(variable),
            _ => 0,
        };
        let names = arguments(formula).filter_map(|argument| match argument {
            Argument::Name(at) => self.input.names.get(at as usize),
            Argument::Variable(_) => None,
        });
        let names = names.map(|name| name.name.len().saturating_add(sort(name.sort)));
        names.fold(own, usize::saturating_add) / 64
    }

    /// Writes what a formula is, without its arguments and its parts.
    fn head<S: KeySink>(&self, key: &mut KeyWriter<S>, formula: &Formula<'a>) {
        let sort = |at: u32| self.input.carriers[at as usize].name;
        let ranges = |variable: u32| sort(self.input.variables[variable as usize].sort);
        match *formula {
            Formula::Atom { relation, .. } => {
                let relation = &self.input.relations[relation as usize];
                key.uint(0).text(relation.name);
                key.uint(relation.arguments.len() as u64);
            }
            Formula::Equal(..) => drop(key.uint(1)),
            Formula::Not(_) => drop(key.uint(2)),
            Formula::And(parts) => drop(key.uint(3).uint(parts.len() as u64)),
            Formula::Or(parts) => drop(key.uint(4).uint(parts.len() as u64)),
            Formula::Implies(..) => drop(key.uint(5)),
            Formula::Iff(..) => drop(key.uint(6)),
            Formula::ForAll { variable, .. } => drop(key.uint(7).text(ranges(variable))),
            Formula::Exists { variable, .. } => drop(key.uint(8).text(ranges(variable))),
        }
    }

    /// Writes an argument, or returns the variable that nothing binds. A
    /// variable is written as the number of quantifiers around its own.
    fn operand(
        &self,
        key: &mut KeyWriter<Sha256>,
        argument: Argument,
        walk: &Walk,
    ) -> Result<(), u32> {
        match argument {
            Argument::Name(at) => {
                let name = &self.input.names[at as usize];
                let sort = self.input.carriers[name.sort as usize].name;
                key.uint(0).text(name.name).text(sort);
            }
            Argument::Variable(at) => {
                let level = walk.levels[at as usize].ok_or(at)?;
                key.uint(1).uint(u64::from(level));
            }
        }
        Ok(())
    }
}

/// One entry of the walk over a sentence.
#[derive(Debug, Clone, Copy)]
enum Visit {
    Formula(u32),
    /// The scope of a quantifier ends, and its variable has its earlier
    /// binder again.
    Leave {
        variable: u32,
        outer: Option<u32>,
    },
}

/// The state of the walk over a sentence.
struct Walk {
    /// The number of quantifiers around the binder of each variable that is
    /// bound.
    levels: Vec<Option<u32>>,
    depth: u32,
    stack: Vec<Visit>,
    occurrences: u64,
}
