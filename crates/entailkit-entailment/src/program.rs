// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The theory a graph states under a profile.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Write as _};
use core::mem::take;

use entailkit_core::{
    Diagnostic, HandleError, Kind, Quantity, Scratch, SourcePath, SourceRef, bytes_of, entered,
    grow, map_bytes,
};
use entailkit_datalog::{Halt, Materialization, saturate};
use entailkit_evidence::{Charge, Closure, Meter, Mismatch, Stop};
use entailkit_ir::{
    Force, Literal as Signed, Part, Premise, PreparedTheory, ScopeId, ScopeRef, SymbolRef, TermRef,
    TheoryDraft, TypeRef, VariableRef,
};
use entailkit_rdf::{Direction, Term, Triple};
use entailkit_terms::SymbolId;
use entailkit_theories::Datatype;
use thin_rust_error::{ErrorValue, StructuredError};

use crate::output::is_reserved;
use crate::rif::{Frame, RifRule, RifRules, RifTerm};
use crate::rules::{Clause, Mark, Profile, Relation, Slot, is_member, is_recognized};

mod datatype;
mod rebuild;
pub use datatype::Boundary;
use datatype::Values;

/// The relation that holds of the subject, the predicate and the object of
/// a triple. No name of a constant is equal to it.
const RELATION: &str = "triple";
/// The scope of the triples of the graph and of what the rules read of its
/// terms.
const GRAPH: &str = "graph";
/// The scope of the axioms.
const AXIOMS: &str = "axioms";

/// Why a graph is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphFault {
    /// The subject of a triple is a literal or a triple term. RDF admits an
    /// identifier and a blank node there.
    Subject,
    /// A direct literal object has no value for its declared datatype in D or OWL RL.
    IllTyped(Datatype),
    /// The theory of the graph holds more declarations of one kind than a
    /// handle can name.
    Full(HandleError),
}

impl GraphFault {
    /// The kind of the diagnostic that reports the fault.
    const fn kind(self) -> Kind {
        match self {
            Self::Subject | Self::IllTyped(_) => Kind::InvalidInput,
            Self::Full(_) => Kind::LimitExceeded,
        }
    }
}

impl From<HandleError> for GraphFault {
    fn from(error: HandleError) -> Self {
        Self::Full(error)
    }
}

impl fmt::Display for GraphFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Subject => {
                formatter.write_str("the subject is neither an identifier nor a blank node")
            }
            Self::IllTyped(datatype) => {
                write!(formatter, "invalid lexical form for {}", datatype.iri())
            }
            Self::Full(error) => error.fmt(formatter),
        }
    }
}

impl core::error::Error for GraphFault {}

impl StructuredError for GraphFault {
    thin_rust_error::error_visit! {
        Subject => "graph-fault-subject" {},
        IllTyped(datatype) => "graph-fault-ill-typed" { "datatype" => Identifier(datatype.iri()) },
        Full(error) => "graph-fault-full" { "cause" => Cause(error) },
    }
}

/// Why a graph gave no program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The meter refused a reservation.
    Stopped(Stop),
    /// The graph is invalid, too large or has an ill-typed object under D or OWL RL.
    /// A diagnostic about a triple names it by its position.
    Faults(Vec<Diagnostic<GraphFault>>),
}

impl StructuredError for Unread {
    thin_rust_error::error_visit! {
        Stopped(stop) => "unread-stopped" { "cause" => Cause(stop) },
        Faults(diagnostics) => "unread-faults" {
            "diagnostics" => List(diagnostics.iter().map(|fault| ErrorValue::Cause(fault))),
        },
    }
}

/// The rules that a program states beside its graph.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Laws<'a> {
    /// Those of a profile, with its axioms.
    Profile(Profile),
    /// Those of a caller.
    Rif(RifRules<'a>),
}

/// A graph and some rules as one theory: those of a profile with its axioms,
/// or those of a caller.
///
/// The theory has one sort, whose members are the terms of the graph and of
/// the rules, and one relation of three operands. A term is a constant
/// named by its content. Equal RDF terms have one constant, including
/// literals whose language tags differ only in ASCII case. The table from
/// constants to terms stays in the program, so results are read with no
/// text of a term parsed.
#[derive(Debug)]
pub struct Program<'a> {
    pub(crate) laws: Laws<'a>,
    draft: TheoryDraft,
    /// The term each constant names.
    pub(crate) terms: BTreeMap<Box<str>, Term<'a>>,
    /// The distinct triples of the graph. The claims of the
    /// theory state them first and the axioms after them.
    pub(crate) stated: u64,
    pub(crate) datatypes: Option<Boundary>,
    members: Vec<&'a str>,
    /// The labels of the graph that a new blank node could have, those
    /// inside a triple term included.
    pub(crate) labels: BTreeSet<&'a str>,
    /// The bytes of the names of the constants.
    named: u64,
    /// The levels that the triple terms of the graph nest to, for a profile
    /// whose rules read them.
    pub(crate) levels: usize,
}

impl<'a> Program<'a> {
    /// Reads a graph under a profile.
    ///
    /// A repeated triple is stated once, and so is an axiom that the graph
    /// states. The order of the triples does not change the theory. The
    /// reading reserves a step for each term, for each line of 64 bytes of
    /// its name, for each triple and for each place of a rule or an axiom,
    /// charged to [`Charge::Reading`]. The steps of a triple are reserved
    /// together, with those of its names, before its text is read or copied
    /// and before a fault in it is recorded. Those of the parts of a triple
    /// term come before them. A profile that types the terms inside a triple
    /// term reads the name of each of them again. D and OWL RL also reserve the cost
    /// of reading and
    /// grouping direct literal objects, the membership tests and each row
    /// it states about their values: their kinds, representatives and, under
    /// OWL RL, digits and cardinalities, with what each kind and digit is. Each merge level
    /// charges both index moves and both reads of the 64-byte blocks
    /// of each spelling. Choosing the least term charges a pass over the keys.
    ///
    /// # Errors
    ///
    /// Returns [`Unread::Stopped`] when the meter refuses a reservation, and
    /// [`Unread::Faults`] with one diagnostic for each triple at fault. The
    /// path of a fault is `triples[i].subject` for a triple of the graph,
    /// with one `object` more before `subject` for each triple term the
    /// subject lies in. An ill-typed direct object under D or OWL RL has the path
    /// `triples[i].object`. Terms outside the fragment supply no value.
    pub fn read(
        profile: Profile,
        graph: &[Triple<'a>],
        meter: &mut dyn Meter,
    ) -> Result<Self, Unread> {
        Self::state(Laws::Profile(profile), graph, meter)
    }

    /// Reads a graph under the rules of a caller.
    ///
    /// The graph is read as [`Program::read`] reads it under
    /// [`Profile::Simple`]. The reading also reserves a step for each rule
    /// and, for a rule with a head, one for each of its frames and what the
    /// name of the term or the variable in each place takes. Equal terms of
    /// the graph and of the rules with a head have one constant, and the
    /// output borrows the least spelling of a language tag among both.
    ///
    /// # Errors
    ///
    /// Returns [`Unread`] as [`Program::read`] does.
    pub fn of_rules(
        rules: RifRules<'a>,
        graph: &[Triple<'a>],
        meter: &mut dyn Meter,
    ) -> Result<Self, Unread> {
        Self::state(Laws::Rif(rules), graph, meter)
    }

    fn state(laws: Laws<'a>, graph: &[Triple<'a>], meter: &mut dyn Meter) -> Result<Self, Unread> {
        meter.attribute(Charge::Reading);
        let is_rl = matches!(laws, Laws::Profile(profile) if profile.is_rl());
        let mut reader = Reader::open(laws, meter).map_err(Unread::whole)?;
        let mut faults: Vec<Diagnostic<GraphFault>> = Vec::new();
        for (index, triple) in graph.iter().enumerate() {
            match reader.triple(triple) {
                Ok(()) => {}
                Err((Fault::Stopped(stop), _)) => return Err(Unread::Stopped(stop)),
                Err((Fault::Graph(fault), depth)) => {
                    grow(&mut faults, 1, &mut *reader.meter).map_err(Unread::Stopped)?;
                    let position = u32::try_from(index).unwrap_or(u32::MAX);
                    let mut path = SourcePath::root();
                    path.grow(depth.saturating_add(3), &mut *reader.meter)
                        .map_err(Unread::Stopped)?;
                    path = path.field("triples").index(position);
                    if fault == GraphFault::Subject {
                        for _ in 0..depth {
                            path = path.field("object");
                        }
                        path = path.field("subject");
                    } else if matches!(fault, GraphFault::IllTyped(_)) {
                        path = path.field("object");
                    }
                    faults.push(Diagnostic::new(fault.kind(), path, fault));
                }
            }
        }
        let stated = reader.rows.len() as u64;
        let mut members = Vec::new();
        let mut datatypes = None;
        if faults.is_empty() {
            if let Some(values) = reader.values.take() {
                datatypes = Some(values.state(&mut reader, is_rl).map_err(Unread::whole)?);
            }
            if reader.enact(laws).map_err(Unread::whole)? {
                let bytes = bytes_of::<&str>(reader.members.len());
                reader
                    .meter
                    .hold(Quantity::Memory, bytes)
                    .map_err(Unread::Stopped)?;
                members = Vec::with_capacity(reader.members.len());
                members.extend(&reader.members);
            }
        } else if let Some(values) = reader.values.take() {
            values.discard(reader.meter);
        }
        let Reader {
            meter,
            draft,
            terms,
            labels,
            named,
            memory,
            levels,
            ..
        } = reader;
        let program = Self {
            laws,
            draft,
            terms,
            stated,
            datatypes,
            members,
            labels,
            named,
            levels,
        };
        memory.end(meter);
        if faults.is_empty() {
            Ok(program)
        } else {
            let bytes = program.memory();
            drop(program);
            meter.release(Quantity::Memory, bytes);
            Err(Unread::Faults(faults))
        }
    }

    /// The bytes the program requests besides itself, with its maps at an
    /// upper bound. [`Program::read`] leaves them held.
    #[must_use]
    pub fn memory(&self) -> u64 {
        self.draft
            .memory()
            .saturating_add(map_bytes::<(Box<str>, Term<'_>)>(self.terms.len()))
            .saturating_add(self.named)
            .saturating_add(bytes_of::<&str>(self.members.capacity()))
            .saturating_add(map_bytes::<&str>(self.labels.len()))
    }

    /// Drops the draft of the theory, which nothing reads once the theory is
    /// admitted, and gives its memory back.
    pub fn admitted(&mut self, meter: &mut dyn Meter) {
        let bytes = self.draft.memory();
        drop(take(&mut self.draft));
        meter.release(Quantity::Memory, bytes);
    }

    /// The theory, for admission. It is empty after [`Program::admitted`].
    #[must_use]
    pub const fn draft(&self) -> &TheoryDraft {
        &self.draft
    }

    /// Each `rdf:_n` whose axioms the theory holds, in text order: those
    /// the graph names, inside a triple term included. A profile that
    /// states no axiom of an `rdf:_n` has none.
    #[must_use]
    pub fn members(&self) -> &[&'a str] {
        &self.members
    }

    /// Whether the theory has a rule that creates a node, so that only a
    /// chase closes it.
    #[must_use]
    pub fn creates_nodes(theory: &PreparedTheory) -> bool {
        theory.existential_rule().is_some()
    }

    /// The relation of the triples in a prepared form of the theory.
    ///
    /// # Errors
    ///
    /// Returns [`Mismatch::Foreign`] for a theory prepared from another
    /// draft that has no such relation.
    pub fn relation(theory: &PreparedTheory) -> Result<SymbolId, Mismatch> {
        theory.terms().named(RELATION).ok_or(Mismatch::Foreign)
    }

    /// The relation whose closure covers the selected regime. In OWL RL
    /// an empty violation table is itself a conclusion to check. Every
    /// violation rule depends on the triple relation.
    ///
    /// # Errors
    ///
    /// Returns [`Mismatch::Foreign`] if the theory has no triple relation.
    pub fn root(theory: &PreparedTheory) -> Result<SymbolId, Mismatch> {
        let triples = Self::relation(theory)?;
        Ok(theory
            .terms()
            .named(Relation::Violation.name())
            .unwrap_or(triples))
    }

    /// The names selected by every materialization, in premise order.
    pub const SCOPES: [&'static str; 2] = [GRAPH, AXIOMS];

    /// The scopes of the graph and of the axioms in a prepared form of the
    /// theory.
    #[must_use]
    pub fn premises(theory: &PreparedTheory) -> Vec<ScopeId> {
        let scopes = Self::SCOPES.into_iter();
        scopes.filter_map(|name| theory.scope(name)).collect()
    }

    /// Proposes the closure of the graph under a profile that creates no
    /// node.
    ///
    /// `theory` is the theory prepared from [`Program::draft`]. The facts
    /// go to `state`, which starts empty, and a call that stops leaves
    /// there what a later call with the same theory continues. The closure is
    /// a proposal, and a caller reads results only from one that a checker
    /// accepted.
    ///
    /// # Errors
    ///
    /// Returns the [`Halt`] of [`saturate`].
    pub fn derive(
        theory: &PreparedTheory,
        state: &mut Materialization,
        meter: &mut dyn Meter,
    ) -> Result<Closure, Halt> {
        let relation = Self::root(theory).map_err(Halt::Failed)?;
        let premises = Self::premises(theory);
        saturate(theory, relation, &premises, state, meter)
    }
}

/// Why a triple is not read.
#[derive(Clone, Copy)]
enum Fault {
    Stopped(Stop),
    Graph(GraphFault),
}

impl From<Stop> for Fault {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

impl From<HandleError> for Fault {
    fn from(error: HandleError) -> Self {
        Self::Graph(error.into())
    }
}

impl Unread {
    /// A fault that lies in no triple.
    fn whole(fault: Fault) -> Self {
        match fault {
            Fault::Stopped(stop) => Self::Stopped(stop),
            Fault::Graph(fault) => Self::Faults(alloc::vec![Diagnostic::new(
                fault.kind(),
                SourcePath::root().field("triples"),
                fault,
            )]),
        }
    }
}

/// The variables of a rule of a caller that its frames so far name.
#[derive(Default)]
struct Bound<'a> {
    variables: Vec<VariableRef>,
    places: BTreeMap<&'a str, TermRef>,
    /// The memory of both.
    held: u64,
}

/// A draft that is being read into.
struct Reader<'a, 'm> {
    meter: &'m mut dyn Meter,
    draft: TheoryDraft,
    /// The type of the terms.
    ty: TypeRef,
    relation: TermRef,
    graph: ScopeRef,
    axioms: ScopeRef,
    source: SourceRef,
    terms: BTreeMap<Box<str>, Term<'a>>,
    constants: BTreeMap<Box<str>, TermRef>,
    rows: BTreeSet<[TermRef; 3]>,
    /// The subject, the predicate and the object of each triple term of the
    /// graph, for a profile whose rules read them.
    parts: BTreeMap<TermRef, [TermRef; 3]>,
    /// The levels that they nest to.
    levels: usize,
    /// Whether the rules of the profile read them.
    parted: bool,
    members: BTreeSet<&'a str>,
    labels: BTreeSet<&'a str>,
    /// The relations beside that of the triples that the rules use.
    marks: BTreeMap<Relation, TermRef>,
    /// D and OWL RL read the values of the graph's literal objects.
    values: Option<Values<'a>>,
    /// The bytes of the names of the constants.
    named: u64,
    /// The memory of what the reading drops when it ends: the names of the
    /// triple that is read, and every map that the program does not keep.
    memory: Scratch,
}

impl<'a, 'm> Reader<'a, 'm> {
    fn open(laws: Laws<'_>, meter: &'m mut dyn Meter) -> Result<Self, Fault> {
        let (valued, parted) = match laws {
            Laws::Profile(profile) => (
                !profile.datatype_map().is_empty(),
                profile.reads(Relation::TripleTermParts),
            ),
            Laws::Rif(_) => (false, false),
        };
        let mut draft = TheoryDraft::new();
        let first = [
            Part::Sort,
            Part::Type,
            Part::Symbol,
            Part::Term,
            Part::Scope,
        ];
        for part in first {
            draft.room(part, meter)?;
        }
        let names = ["term", RELATION, GRAPH, AXIOMS].map(str::len);
        meter.hold(Quantity::Memory, names.into_iter().sum::<usize>() as u64)?;
        let sort = draft.sort("term")?;
        let ty = draft.base(sort)?;
        let mut relation = draft.prop()?;
        for _ in 0..3 {
            draft.room(Part::Type, meter)?;
            relation = draft.arrow(ty, relation)?;
        }
        let relation = draft.symbol(RELATION, relation)?;
        Ok(Self {
            meter,
            ty,
            relation: draft.constant(relation)?,
            graph: draft.scope(GRAPH)?,
            axioms: draft.scope(AXIOMS)?,
            source: SourceRef::new(GRAPH),
            draft,
            terms: BTreeMap::new(),
            constants: BTreeMap::new(),
            rows: BTreeSet::new(),
            parts: BTreeMap::new(),
            levels: 0,
            parted,
            members: BTreeSet::new(),
            labels: BTreeSet::new(),
            marks: BTreeMap::new(),
            values: valued.then(Values::default),
            named: 0,
            memory: Scratch::default(),
        })
    }

    /// States a triple of the graph. A subject at fault comes with the
    /// number of triple terms it lies in.
    fn triple(&mut self, triple: &Triple<'a>) -> Result<(), (Fault, usize)> {
        let whole = |fault| (fault, 0);
        let sizes = Sizes::of(triple, self.meter)?;
        self.room(&sizes).map_err(|stop| (stop.into(), 0))?;
        let predicate = Term::Iri(triple.predicate);
        let terms = [triple.subject, predicate, triple.object];
        let (members, labels) = (self.members.len(), self.labels.len());
        let mut row = [self.relation; 3];
        let mut result = Ok(());
        for ((term, size), place) in terms.into_iter().zip(sizes.names).zip(&mut row) {
            let name = name(term, size, &mut |term| match term {
                Term::Iri(name) if is_member(name) => {
                    self.members.insert(name);
                }
                Term::Blank(label) if is_reserved(label) => {
                    self.labels.insert(label);
                }
                _ => {}
            });
            match self.constant(name, term) {
                Ok(constant) => *place = constant,
                Err(fault) => {
                    result = Err(whole(fault));
                    break;
                }
            }
        }
        let spare = entered::<&str>(members, sizes.parts)
            .saturating_sub(entered::<&str>(members, self.members.len() - members));
        self.forget(spare);
        let spare = entered::<&str>(labels, sizes.parts)
            .saturating_sub(entered::<&str>(labels, self.labels.len() - labels));
        self.meter.release(Quantity::Memory, spare);
        result?;
        if self.parted {
            let [_, _, size] = sizes.names;
            self.quoted(row[2], triple.object, size).map_err(whole)?;
        }
        self.claim(row, self.graph).map_err(whole)
    }

    /// Lists the parts of an object that is a triple term, and of each triple
    /// term inside it. A name that is read again can have the least spelling
    /// of a tag, so a term that is known is walked too.
    fn quoted(&mut self, whole: TermRef, object: Term<'a>, size: usize) -> Result<(), Fault> {
        let (mut whole, mut term, mut size) = (whole, object, size);
        let mut level = 0;
        while let Some(inner) = content(term) {
            level += 1;
            let predicate = Term::Iri(inner.predicate);
            let [subject, relation] = [inner.subject, predicate].map(length);
            let opened = length(term)
                .saturating_add(subject)
                .saturating_add(relation);
            // The name of the object ends that of the triple term.
            size = size.saturating_sub(opened);
            let parts = [
                self.stated(inner.subject, subject)?,
                self.stated(predicate, relation)?,
                self.stated(inner.object, size)?,
            ];
            if !self.parts.contains_key(&whole) {
                self.memory
                    .enter::<(TermRef, [TermRef; 3]), _>(self.parts.len(), self.meter)?;
                self.parts.insert(whole, parts);
            }
            let [_, _, object] = parts;
            (whole, term) = (object, inner.object);
        }
        self.levels = self.levels.max(level);
        Ok(())
    }

    /// Holds the memory of the names of a triple, and of the members and the
    /// labels that its terms can add.
    fn room(&mut self, sizes: &Sizes) -> Result<(), Stop> {
        let names = sizes.names.iter().map(|&size| size as u64);
        let members = entered::<&str>(self.members.len(), sizes.parts);
        let held = names.fold(members, u64::saturating_add);
        self.memory.hold(held, self.meter)?;
        let labels = entered::<&str>(self.labels.len(), sizes.parts);
        self.meter.hold(Quantity::Memory, labels)
    }

    /// Gives back some of what the reading holds until it ends.
    fn forget(&mut self, bytes: u64) {
        let left = self.memory.held().saturating_sub(bytes);
        self.memory.rewind(left, self.meter);
    }

    /// States a declaration that boxes at most some bytes, once the draft
    /// has room for it. What it does not box is given back.
    fn declare<T>(
        &mut self,
        part: Part,
        most: u64,
        state: impl FnOnce(&mut TheoryDraft) -> Result<T, HandleError>,
    ) -> Result<T, Fault> {
        self.draft.room(part, self.meter)?;
        self.meter.hold(Quantity::Memory, most)?;
        let before = self.draft.memory();
        let stated = state(&mut self.draft)?;
        let boxed = self.draft.memory().saturating_sub(before);
        self.meter
            .release(Quantity::Memory, most.saturating_sub(boxed));
        Ok(stated)
    }

    /// The constant of a term, by its name, whose memory is held. It is
    /// stated once.
    fn constant(&mut self, name: String, term: Term<'a>) -> Result<TermRef, Fault> {
        let size = name.capacity() as u64;
        if let Some(&known) = self.constants.get(name.as_str()) {
            // Borrow the least spelling present so input order cannot
            // choose the case of a tag in the output.
            if let Some(tag) = language_tag(term)
                && let Some(held) = self.terms.get_mut(name.as_str())
                && language_tag(*held).is_some_and(|previous| tag < previous)
            {
                *held = term;
            }
            drop(name);
            self.forget(size);
            return Ok(known);
        }
        let ty = self.ty;
        let symbol = self.declare(Part::Symbol, size, |draft| draft.symbol(&name, ty))?;
        let constant = self.declare(Part::Term, 0, |draft| draft.constant(symbol))?;
        if let (Some(values), Term::Literal(literal)) = (&mut self.values, term)
            && let Err(fault) = values.insert(literal, constant, self.meter)
        {
            drop(name);
            self.forget(size);
            return Err(fault);
        }
        self.memory
            .enter::<(Box<str>, TermRef), _>(self.constants.len(), self.meter)?;
        let entry = entered::<(Box<str>, Term<'_>)>(self.terms.len(), 1);
        self.meter
            .hold(Quantity::Memory, entry.saturating_add(size))?;
        let name: Box<str> = name.into();
        self.constants.insert(name.clone(), constant);
        self.named = self.named.saturating_add(size);
        self.terms.insert(name, term);
        Ok(constant)
    }

    fn iri(&mut self, iri: &'a str) -> Result<TermRef, Fault> {
        self.simple(Term::Iri(iri))
    }

    /// The constant of a term that is no triple term.
    fn simple(&mut self, term: Term<'a>) -> Result<TermRef, Fault> {
        self.stated(term, length(term))
    }

    /// The constant of a term whose name has a size. Its members and its labels
    /// are not noted.
    fn stated(&mut self, term: Term<'a>, size: usize) -> Result<TermRef, Fault> {
        self.meter.reserve(price(size))?;
        self.memory.hold(size as u64, self.meter)?;
        self.constant(name(term, size, &mut |_| {}), term)
    }

    /// Asserts a row in a scope unless it is stated already. Its step is
    /// reserved by the caller.
    fn claim(&mut self, row: [TermRef; 3], scope: ScopeRef) -> Result<(), Fault> {
        self.memory
            .enter::<[TermRef; 3], _>(self.rows.len(), self.meter)?;
        if self.rows.insert(row) {
            let atom = self.apply(self.relation, &row)?;
            self.assert(atom, scope)?;
        } else {
            self.forget(entered::<[TermRef; 3]>(self.rows.len(), 1));
        }
        Ok(())
    }

    /// The atom of a relation over a row.
    fn apply(&mut self, relation: TermRef, row: &[TermRef]) -> Result<Signed, Fault> {
        let most = bytes_of::<TermRef>(row.len());
        let atom = self.declare(Part::Term, most, |draft| draft.apply(relation, row))?;
        Ok(Signed::positive(atom))
    }

    fn assert(&mut self, atom: Signed, scope: ScopeRef) -> Result<(), Fault> {
        let named = self.source.as_str().len() as u64;
        self.draft.room(Part::Claim, self.meter)?;
        self.meter.hold(Quantity::Memory, named)?;
        let source = self.source.clone();
        self.draft.claim(atom, scope, Force::Asserted, source)?;
        Ok(())
    }

    /// States what the rules read of the terms of the graph, those inside a
    /// triple term included.
    fn objects(&mut self, profile: Profile) -> Result<(), Fault> {
        let literals = profile.reads(Relation::Literal);
        let quoted = profile.reads(Relation::TripleTerm);
        if !(literals || quoted) {
            return Ok(());
        }
        self.meter.reserve(self.terms.len() as u64)?;
        let mark = self.memory.held();
        let mut stated = Vec::new();
        for (name, term) in &self.terms {
            let datatype = match term {
                Term::Literal(literal) if literals && is_recognized(literal.datatype) => {
                    Some(literal.datatype)
                }
                term if quoted && content(*term).is_some() => None,
                _ => continue,
            };
            if let Some(&constant) = self.constants.get(name) {
                self.memory.grow(&mut stated, 1, self.meter)?;
                stated.push((constant, datatype));
            }
        }
        let listed = self.memory.held().saturating_sub(mark);
        for (constant, datatype) in stated {
            if let Some(datatype) = datatype {
                let datatype = self.iri(datatype)?;
                self.given(Relation::Literal, &[constant, datatype])?;
            } else {
                self.given(Relation::TripleTerm, &[constant])?;
            }
        }
        self.forget(listed);
        // The list stays held with the maps that the reading drops.
        for (whole, [subject, predicate, object]) in take(&mut self.parts) {
            let row = [whole, subject, predicate, object];
            self.given(Relation::TripleTermParts, &row)?;
        }
        Ok(())
    }

    /// Asserts a row beside the triples in the scope of the graph.
    fn given(&mut self, relation: Relation, row: &[TermRef]) -> Result<(), Fault> {
        self.meter.reserve(1)?;
        let relation = self.marking(relation, row.len())?;
        let atom = self.apply(relation, row)?;
        self.assert(atom, self.graph)
    }

    /// States the rules of a program with what they read of the graph, and
    /// returns whether they come with an axiom of each `rdf:_n` of the graph.
    fn enact(&mut self, laws: Laws<'a>) -> Result<bool, Fault> {
        match laws {
            Laws::Profile(profile) => {
                self.objects(profile)?;
                self.laws(profile)?;
                Ok(profile.member_axioms().next().is_some())
            }
            Laws::Rif(rules) => {
                for rule in rules.rules() {
                    self.ruling(rule)?;
                }
                Ok(false)
            }
        }
    }

    /// States the axioms and the rules of a profile.
    fn laws(&mut self, profile: Profile) -> Result<(), Fault> {
        for &[subject, predicate, object] in profile.axioms() {
            self.axiom([subject, predicate, object])?;
        }
        // An axiom adds no member, so the set is put back as it was.
        let members = take(&mut self.members);
        for &member in &members {
            for &[predicate, object] in profile.member_axioms() {
                self.axiom([member, predicate, object])?;
            }
        }
        self.members = members;
        for clause in profile.clauses() {
            self.law(clause)?;
        }
        self.rebuild(profile)?;
        for law in profile.laws() {
            let width = law.width();
            let count = usize::try_from(width).map_err(|_overflow| HandleError::Full)?;
            self.meter.reserve(law.body.len() as u64 + 1)?;
            let temporary = bytes_of::<(VariableRef, TermRef)>(count)
                + bytes_of::<Signed>(law.body.len())
                + bytes_of::<TermRef>(3);
            self.memory.hold(temporary, self.meter)?;
            let (variables, references) = self.bind(width)?;
            let mut literals = Vec::with_capacity(law.body.len());
            for premise in law.body {
                literals.push(self.mark(premise, &references)?);
            }
            let head = self.mark(&law.head, &references)?;
            self.regular(&variables, &literals, head)?;
            drop((variables, references, literals));
            self.forget(temporary);
        }
        Ok(())
    }

    /// The variables of a clause, each with the term that names it.
    fn bind(&mut self, width: u32) -> Result<(Vec<VariableRef>, Vec<TermRef>), Fault> {
        let count = usize::try_from(width).map_err(|_overflow| HandleError::Full)?;
        let mut variables = Vec::with_capacity(count);
        let mut references = Vec::with_capacity(count);
        for number in 0..width {
            self.meter.reserve(1)?;
            let (variable, reference) = self.variable(number)?;
            variables.push(variable);
            references.push(reference);
        }
        Ok((variables, references))
    }

    fn regular(
        &mut self,
        variables: &[VariableRef],
        literals: &[Signed],
        head: Signed,
    ) -> Result<(), Fault> {
        let boxed = rule_bytes(variables.len(), literals.len());
        self.declare(Part::Rule, boxed, |draft| {
            draft.rule(variables, literals, head)
        })
    }

    /// States one clause.
    fn law(&mut self, clause: &Clause) -> Result<(), Fault> {
        let (variables, references) = self.bind(clause.width())?;
        let mut literals =
            Vec::with_capacity(clause.body.len().saturating_add(clause.beside.len()));
        for pattern in clause.body {
            literals.push(self.literal(pattern, &references)?);
        }
        for mark in clause.beside {
            literals.push(self.mark(mark, &references)?);
        }
        let head = self.literal(&clause.head, &references)?;
        let Some(mark) = &clause.node else {
            return self.regular(&variables, &literals, head);
        };
        let boxed = rule_bytes(variables.len(), literals.len());
        // The row that names what the node is for comes first: a check of
        // the head then looks up one row in place of a pass over the triples.
        let mark = self.mark(mark, &references)?;
        let premises: Vec<Premise> = literals.into_iter().map(Premise::Literal).collect();
        let universals = variables.len().saturating_sub(1);
        let (universals, nodes) = variables.split_at(universals);
        self.declare(Part::Rule, boxed, |draft| {
            draft.clause(universals, nodes, &premises, &[&[mark, head]])
        })
    }

    /// A constant of the theory that names no RDF term. Its name opens as no
    /// name of a term does, so it occurs in no triple.
    fn private(&mut self, name: fmt::Arguments<'_>) -> Result<TermRef, Fault> {
        self.meter.reserve(1)?;
        let mut length = Length(0);
        // Neither counting nor writing to a string fails.
        let _ = length.write_fmt(name);
        let size = length.0 as u64;
        self.memory.hold(size, self.meter)?;
        let mut text = String::with_capacity(length.0);
        let _ = text.write_fmt(name);
        let ty = self.ty;
        let symbol = self.declare(Part::Symbol, size, |draft| draft.symbol(&text, ty))?;
        drop(text);
        self.forget(size);
        self.declare(Part::Term, 0, |draft| draft.constant(symbol))
    }

    /// Declares the variable of a number and refers to it.
    fn variable(&mut self, number: u32) -> Result<(VariableRef, TermRef), Fault> {
        let mut name = String::new();
        // Writing to a string does not fail.
        let _ = write!(name, "v{number}");
        let (ty, most) = (self.ty, name.len() as u64);
        let variable = self.declare(Part::Variable, most, |draft| draft.variable(&name, ty))?;
        let reference = self.declare(Part::Term, 0, |draft| draft.reference(variable))?;
        Ok((variable, reference))
    }

    /// States a rule of a caller. Its variables are numbered by their first
    /// place, so their names do not reach the theory.
    fn ruling(&mut self, rule: &RifRule<'a>) -> Result<(), Fault> {
        self.meter.reserve(1)?;
        // Admission refuses a head of no atom, which concludes nothing.
        if rule.head.is_empty() {
            return Ok(());
        }
        let (wide, tall) = (rule.body.len(), rule.head.len());
        let mut own = bytes_of::<Premise>(wide).saturating_add(bytes_of::<Signed>(tall));
        self.memory.hold(own, self.meter)?;
        let mut bound = Bound::default();
        let mut premises = Vec::with_capacity(wide);
        for frame in rule.body {
            premises.push(Premise::Literal(self.frame(frame, &mut bound)?));
        }
        let mut head = Vec::with_capacity(tall);
        for frame in rule.head {
            head.push(self.frame(frame, &mut bound)?);
        }
        let variables = &bound.variables;
        let boxed = bytes_of::<VariableRef>(variables.len())
            .saturating_add(bytes_of::<Premise>(wide))
            .saturating_add(bytes_of::<Signed>(tall))
            .saturating_add(bytes_of::<Box<[Signed]>>(1));
        self.declare(Part::Rule, boxed, |draft| {
            draft.clause(variables, &[], &premises, &[&head])
        })?;
        own = own.saturating_add(bound.held);
        self.forget(own);
        Ok(())
    }

    /// The literal of a frame, whose first use of a variable declares it.
    fn frame(&mut self, frame: &Frame<'a>, bound: &mut Bound<'a>) -> Result<Signed, Fault> {
        self.meter.reserve(1)?;
        let mut row = [self.relation; 3];
        for (term, place) in frame.terms().into_iter().zip(&mut row) {
            *place = match term {
                RifTerm::Constant(term) => self.simple(term)?,
                RifTerm::Variable(name) => {
                    self.meter.reserve(price(name.len()))?;
                    if let Some(&known) = bound.places.get(name) {
                        known
                    } else {
                        let before = self.memory.held();
                        self.memory
                            .enter::<(&str, TermRef), _>(bound.places.len(), self.meter)?;
                        self.memory.grow(&mut bound.variables, 1, self.meter)?;
                        let entered = self.memory.held().saturating_sub(before);
                        bound.held = bound.held.saturating_add(entered);
                        let number = u32::try_from(bound.variables.len())
                            .ok()
                            .ok_or(HandleError::Full)?;
                        let (variable, reference) = self.variable(number)?;
                        bound.variables.push(variable);
                        bound.places.insert(name, reference);
                        reference
                    }
                }
            };
        }
        self.apply(self.relation, &row)
    }

    fn axiom(&mut self, [subject, predicate, object]: [&'a str; 3]) -> Result<(), Fault> {
        self.meter.reserve(1)?;
        let row = [self.iri(subject)?, self.iri(predicate)?, self.iri(object)?];
        self.claim(row, self.axioms)
    }

    /// The literal of a pattern of a clause.
    fn literal(&mut self, pattern: &[Slot; 3], variables: &[TermRef]) -> Result<Signed, Fault> {
        let row = self.row(pattern, variables)?;
        self.apply(self.relation, &row)
    }

    /// The literal of a row beside the triples.
    fn mark(&mut self, mark: &Mark, variables: &[TermRef]) -> Result<Signed, Fault> {
        let row = self.row(mark.slots, variables)?;
        let relation = if mark.relation == Relation::Triple {
            self.relation
        } else {
            self.marking(mark.relation, row.len())?
        };
        self.apply(relation, &row)
    }

    /// A relation beside that of the triples. It is stated at its first use.
    fn marking(&mut self, relation: Relation, width: usize) -> Result<TermRef, Fault> {
        if let Some(&known) = self.marks.get(&relation) {
            return Ok(known);
        }
        let result = self.declare(Part::Type, 0, TheoryDraft::prop)?;
        let symbol = self.applied(relation.name(), width, result)?;
        if relation.is_stated() {
            self.declare(Part::Forbidden, 0, |draft| draft.never_derive(symbol))?;
        }
        let stated = self.declare(Part::Term, 0, |draft| draft.constant(symbol))?;
        self.memory
            .enter::<(Relation, TermRef), _>(self.marks.len(), self.meter)?;
        self.marks.insert(relation, stated);
        Ok(stated)
    }

    /// A symbol that takes a number of terms.
    fn applied(&mut self, name: &str, width: usize, result: TypeRef) -> Result<SymbolRef, Fault> {
        let (item, mut ty) = (self.ty, result);
        for _ in 0..width {
            self.meter.reserve(1)?;
            ty = self.declare(Part::Type, 0, |draft| draft.arrow(item, ty))?;
        }
        let most = name.len() as u64;
        self.declare(Part::Symbol, most, |draft| draft.symbol(name, ty))
    }

    /// The terms of a pattern.
    fn row(&mut self, pattern: &[Slot], variables: &[TermRef]) -> Result<Vec<TermRef>, Fault> {
        let mut row = Vec::with_capacity(pattern.len());
        for slot in pattern {
            row.push(match *slot {
                Slot::Iri(iri) => self.iri(iri)?,
                Slot::Variable(variable) => {
                    self.meter.reserve(1)?;
                    let place = usize::try_from(variable).ok();
                    let reference = place.and_then(|at| variables.get(at));
                    *reference.ok_or(HandleError::Full)?
                }
            });
        }
        Ok(row)
    }
}

fn rule_bytes(variables: usize, literals: usize) -> u64 {
    bytes_of::<VariableRef>(variables).saturating_add(bytes_of::<(Premise, Signed, Box<[Signed]>)>(
        literals.saturating_add(2),
    ))
}

/// Whether two graphs are the same triples in the same order.
///
/// Terms are compared as [`Term`] compares them. A slice is equal to itself,
/// which reads no triple and reserves nothing. For any other pair the
/// comparison reserves, before it reads a term, what [`Program::read`]
/// reserves for the name of a term of that size, charged to
/// [`Charge::Reading`]. Two triple terms are equal as subjects whatever they
/// hold, because no graph has either.
///
/// # Errors
///
/// Returns the [`Stop`] of a meter that refuses a reservation.
pub fn same_graph<'a>(
    given: &[Triple<'a>],
    held: &[Triple<'a>],
    meter: &mut dyn Meter,
) -> Result<bool, Stop> {
    meter.attribute(Charge::Reading);
    if core::ptr::eq(given, held) {
        return Ok(true);
    }
    if given.len() != held.len() {
        return Ok(false);
    }
    for (given, held) in given.iter().zip(held) {
        let (mut given, mut held) = (*given, *held);
        // A triple term nests by its object, so one pass compares any depth.
        loop {
            let predicate = Term::Iri(given.predicate);
            for term in [given.subject, predicate, given.object] {
                meter.reserve(price(length(term)))?;
            }
            let subjects = (given.subject, held.subject);
            let quoted = content(subjects.0).is_some() && content(subjects.1).is_some();
            if given.predicate != held.predicate || !(quoted || subjects.0 == subjects.1) {
                return Ok(false);
            }
            match (content(given.object), content(held.object)) {
                (Some(inner), Some(other)) => (given, held) = (inner, other),
                (None, None) if given.object == held.object => break,
                _ => return Ok(false),
            }
        }
    }
    Ok(true)
}

/// The steps of the reading of a term with a name of a size.
const fn price(size: usize) -> u64 {
    (size as u64).div_ceil(64).saturating_add(1)
}

/// The sizes of the names of a triple that is paid for and is not at fault.
struct Sizes {
    /// Those of the subject, the predicate and the object.
    names: [usize; 3],
    /// The terms that have a name of their own, those inside a triple term
    /// included.
    parts: usize,
}

impl Sizes {
    /// Measures a triple. A subject at fault comes with the number of triple
    /// terms it lies in.
    ///
    /// The steps of the triple and of its three names are reserved together,
    /// before a subject is refused and before the text of a term is read or
    /// copied. Those of the parts of a triple term are reserved before them.
    fn of(triple: &Triple<'_>, meter: &mut dyn Meter) -> Result<Self, (Fault, usize)> {
        let stopped = |stop: Stop| (stop.into(), 0);
        let (object, depth, nested) = object(triple.object, meter).map_err(stopped)?;
        let predicate = length(Term::Iri(triple.predicate));
        let names = [length(triple.subject), predicate, object];
        let steps = names.map(price).into_iter().fold(1, u64::saturating_add);
        meter.reserve(steps).map_err(stopped)?;
        let whole = (!is_resource(triple.subject)).then_some(0);
        if let Some(depth) = nested.or(whole) {
            return Err((Fault::Graph(GraphFault::Subject), depth));
        }
        let parts = depth.saturating_mul(2).saturating_add(3);
        Ok(Self { names, parts })
    }
}

/// The size of the name of an object, the triple terms it nests, and the
/// number of them that the first subject at fault lies in. A triple term nests only by its
/// object, so one pass measures any depth. It reads no text.
fn object(
    mut object: Term<'_>,
    meter: &mut dyn Meter,
) -> Result<(usize, usize, Option<usize>), Stop> {
    let (mut size, mut depth) = (0_usize, 0);
    let mut fault = None;
    while let Some(inner) = content(object) {
        depth += 1;
        meter.reserve(3)?;
        if fault.is_none() && !is_resource(inner.subject) {
            fault = Some(depth);
        }
        for term in [object, inner.subject, Term::Iri(inner.predicate)] {
            size = size.saturating_add(length(term));
        }
        object = inner.object;
    }
    Ok((size.saturating_add(length(object)), depth, fault))
}

/// The content of a triple term, or `None` for another term.
pub(crate) const fn content(term: Term<'_>) -> Option<Triple<'_>> {
    match term {
        Term::Triple(inner) => Some(*inner),
        Term::Built(built) => Some(built.triple()),
        Term::Iri(_) | Term::Blank(_) | Term::Literal(_) => None,
    }
}

/// Whether a term can be a subject.
const fn is_resource(term: Term<'_>) -> bool {
    matches!(term, Term::Iri(_) | Term::Blank(_))
}

/// Only the final object of a chain of triple terms can carry a tag.
fn language_tag(mut term: Term<'_>) -> Option<&str> {
    while let Some(inner) = content(term) {
        term = inner.object;
    }
    match term {
        Term::Literal(literal) => literal.language,
        _ => None,
    }
}

/// The name of the constant of a term, which has a size. The term, or each
/// term inside a triple term, goes to `note`.
///
/// A name opens with a letter for the kind of the term and holds each text
/// after its length, so no name is the start of another and two terms of
/// one name are equal. The name of a triple term is the letter `t` and the
/// names of its parts.
fn name<'a>(mut term: Term<'a>, size: usize, note: &mut dyn FnMut(Term<'a>)) -> String {
    let mut text = String::with_capacity(size);
    // Writing to a string does not fail.
    while let Some(inner) = content(term) {
        let _ = spell(term, &mut text);
        for part in [inner.subject, Term::Iri(inner.predicate)] {
            let _ = spell(part, &mut text);
            note(part);
        }
        term = inner.object;
    }
    let _ = spell(term, &mut text);
    note(term);
    text
}

/// The size of what [`spell`] writes for a term. It reads and copies no
/// text: a tag has one length in every case.
fn length(term: Term<'_>) -> usize {
    let mut length = Length(0);
    // Counting does not fail.
    let _ = spell(term, &mut length);
    length.0
}

/// Writes the name of a term, or the first letter of that of a triple term.
/// Equal terms have one name, so a language tag is in lower case.
fn spell(term: Term<'_>, text: &mut dyn Spelled) -> fmt::Result {
    match term {
        Term::Iri(iri) => part(text, 'i', iri),
        Term::Blank(label) => part(text, 'b', label),
        Term::Literal(literal) => {
            part(text, 'l', literal.lexical)?;
            part(text, '^', literal.datatype)?;
            match literal.language {
                Some(language) => {
                    write!(text, "@{}:", language.len())?;
                    text.tag(language)?;
                }
                None => part(text, '-', "")?,
            }
            part(
                text,
                match literal.direction {
                    None => '-',
                    Some(Direction::LeftToRight) => '>',
                    Some(Direction::RightToLeft) => '<',
                },
                "",
            )
        }
        Term::Triple(_) | Term::Built(_) => text.write_char('t'),
    }
}

/// Writes one text of a name after its kind and its length.
fn part(text: &mut dyn Spelled, kind: char, held: &str) -> fmt::Result {
    write!(text, "{kind}{}:{held}", held.len())
}

/// What a name is written to.
trait Spelled: fmt::Write {
    /// Writes a language tag in lower case.
    fn tag(&mut self, tag: &str) -> fmt::Result;
}

impl Spelled for String {
    fn tag(&mut self, tag: &str) -> fmt::Result {
        self.extend(tag.chars().map(|letter| letter.to_ascii_lowercase()));
        Ok(())
    }
}

impl Spelled for Length {
    fn tag(&mut self, tag: &str) -> fmt::Result {
        self.write_str(tag)
    }
}

/// The number of bytes that are written to it.
struct Length(usize);

impl fmt::Write for Length {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0 = self.0.saturating_add(text.len());
        Ok(())
    }
}
