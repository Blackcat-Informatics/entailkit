// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The theory a graph states under a profile.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Write as _};

use entailkit_core::{Diagnostic, Digest, HandleError, Kind, Sha256, SourcePath, SourceRef};
use entailkit_datalog::{Halt, Materialization, saturate};
use entailkit_evidence::{Charge, Closure, Meter, Mismatch, Stop};
use entailkit_ir::{
    Force, Literal as Signed, Premise, PreparedTheory, ScopeId, ScopeRef, TermRef, TheoryDraft,
    TypeRef,
};
use entailkit_rdf::{Direction, Term, Triple};
use entailkit_terms::SymbolId;

use crate::output::is_reserved;
use crate::rules::{Clause, Mark, Profile, Relation, Slot, is_member, is_recognized};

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
    /// The theory of the graph holds more declarations of one kind than a
    /// handle can name.
    Full(HandleError),
}

impl GraphFault {
    /// The kind of the diagnostic that reports the fault.
    const fn kind(self) -> Kind {
        match self {
            Self::Subject => Kind::InvalidInput,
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
            Self::Full(error) => error.fmt(formatter),
        }
    }
}

impl core::error::Error for GraphFault {}

/// Why a graph gave no program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The meter refused a reservation.
    Stopped(Stop),
    /// The graph is not an RDF 1.2 graph, or it is too large. Each
    /// diagnostic names a triple by its position.
    Faults(Vec<Diagnostic<GraphFault>>),
}

/// A graph, the axioms and the rules of a profile as one theory.
///
/// The theory has one sort, whose members are the terms of the graph and of
/// the rules, and one relation of three operands. A term is a constant
/// named by its content: two terms have one constant exactly when they are
/// equal, compared by their text. Language tags that differ only in case
/// name two constants, although RDF 1.2 takes them as one tag. The table
/// from constants to terms stays in the program, so results are read with no
/// text of a term parsed.
#[derive(Debug)]
pub struct Program<'a> {
    pub(crate) profile: Profile,
    draft: TheoryDraft,
    /// The term each constant names.
    pub(crate) terms: BTreeMap<Box<str>, Term<'a>>,
    /// The triples of the graph that differ in their text. The claims of the
    /// theory state them first and the axioms after them.
    pub(crate) stated: u64,
    members: Vec<&'a str>,
    /// The labels of the graph that a new blank node could have, those
    /// inside a triple term included.
    pub(crate) labels: BTreeSet<&'a str>,
    /// The digest of the names of the terms of the graph, in the order the
    /// graph gives them.
    graph: Digest,
}

impl<'a> Program<'a> {
    /// Reads a graph under a profile.
    ///
    /// A repeated triple is stated once, and so is an axiom that the graph
    /// states. The order of the triples does not change the theory. The
    /// reading reserves a step for each term, for each line of 64 bytes of
    /// its name, for each triple and for each place of a rule or an axiom,
    /// charged to [`Charge::Reading`].
    ///
    /// # Errors
    ///
    /// Returns [`Unread::Stopped`] when the meter refuses a reservation, and
    /// [`Unread::Faults`] with one diagnostic for each triple at fault. The
    /// path of a fault is `triples[i].subject` for a triple of the graph,
    /// with one `object` more before `subject` for each triple term the
    /// subject lies in.
    pub fn read(
        profile: Profile,
        graph: &[Triple<'a>],
        meter: &mut dyn Meter,
    ) -> Result<Self, Unread> {
        meter.attribute(Charge::Reading);
        let mut reader = Reader::open(meter).map_err(Unread::whole)?;
        let mut faults = Vec::new();
        for (index, triple) in graph.iter().enumerate() {
            match reader.triple(triple) {
                Ok(()) => {}
                Err((Fault::Stopped(stop), _)) => return Err(Unread::Stopped(stop)),
                Err((Fault::Graph(fault), depth)) => {
                    let position = u32::try_from(index).unwrap_or(u32::MAX);
                    let mut path = SourcePath::root().field("triples").index(position);
                    if fault == GraphFault::Subject {
                        for _ in 0..depth {
                            path = path.field("object");
                        }
                        path = path.field("subject");
                    }
                    faults.push(Diagnostic::new(fault.kind(), path, fault));
                }
            }
        }
        if !faults.is_empty() {
            return Err(Unread::Faults(faults));
        }
        let stated = reader.rows.len() as u64;
        reader.objects(profile).map_err(Unread::whole)?;
        reader.laws(profile).map_err(Unread::whole)?;
        let members = reader.members.into_iter();
        Ok(Self {
            profile,
            draft: reader.draft,
            terms: reader.terms,
            stated,
            members: members
                .filter(|_| profile.member_axioms().next().is_some())
                .collect(),
            labels: reader.labels,
            graph: reader.names.finish(),
        })
    }

    /// The identity of a graph that no program was read from: a digest of
    /// the names of its terms, in the order of the triples. It is `None` for
    /// triples that are no graph.
    ///
    /// It is one pass over text that the caller holds. It requests no memory
    /// and takes no account.
    #[must_use]
    pub fn named(graph: &[Triple<'_>]) -> Option<Digest> {
        let mut names = Names(Sha256::new());
        for triple in graph {
            names.triple(triple).ok()?;
        }
        Some(names.0.finish())
    }

    /// The identity of the graph, as [`Program::named`] gives it.
    #[must_use]
    pub const fn graph(&self) -> Digest {
        self.graph
    }

    /// Whether a graph is the one this program was read from: the same
    /// triples, compared by their text, in the same order.
    ///
    /// The comparison names every term again and reserves what
    /// [`Program::read`] reserves for the triples of the graph.
    ///
    /// # Errors
    ///
    /// Returns the [`Stop`] of a meter that refuses a reservation.
    pub fn is_of(&self, graph: &[Triple<'_>], meter: &mut dyn Meter) -> Result<bool, Stop> {
        meter.attribute(Charge::Reading);
        let mut names = Sha256::new();
        for triple in graph {
            let row = match row(triple, meter, &mut |_| {}) {
                Ok(row) => row,
                Err((Fault::Stopped(stop), _)) => return Err(stop),
                Err((Fault::Graph(_), _)) => return Ok(false),
            };
            for name in &row {
                priced(name, meter)?;
                names.update(name.as_bytes());
            }
            meter.reserve(1)?;
        }
        Ok(names.finish() == self.graph)
    }

    /// The theory, for admission.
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

    /// The scopes of the graph and of the axioms in a prepared form of the
    /// theory.
    #[must_use]
    pub fn premises(theory: &PreparedTheory) -> Vec<ScopeId> {
        let scopes = [GRAPH, AXIOMS].into_iter();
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
        let relation = Self::relation(theory).map_err(Halt::Failed)?;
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
    members: BTreeSet<&'a str>,
    labels: BTreeSet<&'a str>,
    /// The relations beside that of the triples that the rules use.
    marks: BTreeMap<Relation, TermRef>,
    /// The digest of the names of the terms of the graph so far.
    names: Sha256,
}

impl<'a, 'm> Reader<'a, 'm> {
    fn open(meter: &'m mut dyn Meter) -> Result<Self, Fault> {
        let mut draft = TheoryDraft::new();
        let sort = draft.sort("term")?;
        let ty = draft.base(sort)?;
        let mut relation = draft.prop()?;
        for _ in 0..3 {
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
            members: BTreeSet::new(),
            labels: BTreeSet::new(),
            marks: BTreeMap::new(),
            names: Sha256::new(),
        })
    }

    /// States a triple of the graph. A subject at fault comes with the
    /// number of triple terms it lies in.
    fn triple(&mut self, triple: &Triple<'a>) -> Result<(), (Fault, usize)> {
        let Self {
            meter,
            members,
            labels,
            ..
        } = self;
        let names = row(triple, &mut **meter, &mut |term| match term {
            Term::Iri(name) if is_member(name) => {
                members.insert(name);
            }
            Term::Blank(label) if is_reserved(label) => {
                labels.insert(label);
            }
            _ => {}
        })?;
        for name in &names {
            self.names.update(name.as_bytes());
        }
        let whole = |fault| (fault, 0);
        let [subject, predicate, object] = names;
        let subject = self.constant(subject, triple.subject).map_err(whole)?;
        let predicate = self
            .constant(predicate, Term::Iri(triple.predicate))
            .map_err(whole)?;
        let object = self.constant(object, triple.object).map_err(whole)?;
        self.claim([subject, predicate, object], self.graph)
            .map_err(whole)
    }

    /// The constant of a term. It is stated once.
    fn constant(&mut self, name: String, term: Term<'a>) -> Result<TermRef, Fault> {
        priced(&name, self.meter)?;
        if let Some(&known) = self.constants.get(name.as_str()) {
            return Ok(known);
        }
        let symbol = self.draft.symbol(&name, self.ty)?;
        let constant = self.draft.constant(symbol)?;
        let name: Box<str> = name.into();
        self.constants.insert(name.clone(), constant);
        self.terms.insert(name, term);
        Ok(constant)
    }

    fn iri(&mut self, iri: &'a str) -> Result<TermRef, Fault> {
        let term = Term::Iri(iri);
        self.constant(name(term), term)
    }

    /// Asserts a row in a scope unless it is stated already.
    fn claim(&mut self, row: [TermRef; 3], scope: ScopeRef) -> Result<(), Fault> {
        self.meter.reserve(1)?;
        if self.rows.insert(row) {
            let atom = self.draft.apply(self.relation, &row)?;
            let source = self.source.clone();
            self.draft
                .claim(Signed::positive(atom), scope, Force::Asserted, source)?;
        }
        Ok(())
    }

    /// States what the rules read of the terms of the graph. A constant that
    /// is a literal or a triple term is an object of a triple of the graph,
    /// because no other place of a triple holds one, and a term inside a
    /// triple term has no constant of its own.
    fn objects(&mut self, profile: Profile) -> Result<(), Fault> {
        let literals = profile.reads(Relation::Literal);
        let quoted = profile.reads(Relation::TripleTerm);
        if !(literals || quoted) {
            return Ok(());
        }
        self.meter.reserve(self.terms.len() as u64)?;
        let mut stated = Vec::new();
        for (name, term) in &self.terms {
            let datatype = match term {
                Term::Literal(literal) if literals && is_recognized(literal.datatype) => {
                    Some(literal.datatype)
                }
                Term::Triple(_) if quoted => None,
                _ => continue,
            };
            if let Some(&constant) = self.constants.get(name) {
                stated.push((constant, datatype));
            }
        }
        for (constant, datatype) in stated {
            if let Some(datatype) = datatype {
                let datatype = self.iri(datatype)?;
                self.given(Relation::Literal, &[constant, datatype])?;
            } else {
                self.given(Relation::TripleTerm, &[constant])?;
            }
        }
        Ok(())
    }

    /// Asserts a row beside the triples in the scope of the graph.
    fn given(&mut self, relation: Relation, row: &[TermRef]) -> Result<(), Fault> {
        self.meter.reserve(1)?;
        let relation = self.marking(relation, row.len())?;
        let atom = Signed::positive(self.draft.apply(relation, row)?);
        let source = self.source.clone();
        self.draft
            .claim(atom, self.graph, Force::Asserted, source)?;
        Ok(())
    }

    /// States the axioms and the rules of a profile.
    fn laws(&mut self, profile: Profile) -> Result<(), Fault> {
        for &[subject, predicate, object] in profile.axioms() {
            self.axiom([subject, predicate, object])?;
        }
        for member in self.members.clone() {
            for &[predicate, object] in profile.member_axioms() {
                self.axiom([member, predicate, object])?;
            }
        }
        for clause in profile.clauses() {
            self.law(clause)?;
        }
        Ok(())
    }

    /// States one clause.
    fn law(&mut self, clause: &Clause) -> Result<(), Fault> {
        let mut variables = Vec::new();
        let mut references = Vec::new();
        for number in 0..clause.width() {
            self.meter.reserve(1)?;
            let mut name = String::new();
            // Writing to a string does not fail.
            let _ = write!(name, "v{number}");
            let variable = self.draft.variable(&name, self.ty)?;
            variables.push(variable);
            references.push(self.draft.reference(variable)?);
        }
        let mut literals = Vec::with_capacity(clause.body.len().saturating_add(1));
        for pattern in clause.body {
            literals.push(self.literal(pattern, &references)?);
        }
        if let Some(mark) = &clause.beside {
            literals.push(self.mark(mark, &references)?);
        }
        let head = self.literal(&clause.head, &references)?;
        let Some(mark) = &clause.node else {
            return Ok(self.draft.rule(&variables, &literals, head)?);
        };
        // The row that names what the node is for comes first: a check of
        // the head then looks up one row in place of a pass over the triples.
        let mark = self.mark(mark, &references)?;
        let premises: Vec<Premise> = literals.into_iter().map(Premise::Literal).collect();
        let universals = variables.len().saturating_sub(1);
        let (universals, nodes) = variables.split_at(universals);
        Ok(self
            .draft
            .clause(universals, nodes, &premises, &[&[mark, head]])?)
    }

    fn axiom(&mut self, [subject, predicate, object]: [&'a str; 3]) -> Result<(), Fault> {
        let row = [self.iri(subject)?, self.iri(predicate)?, self.iri(object)?];
        self.claim(row, self.axioms)
    }

    /// The literal of a pattern of a clause.
    fn literal(&mut self, pattern: &[Slot; 3], variables: &[TermRef]) -> Result<Signed, Fault> {
        let row = self.row(pattern, variables)?;
        Ok(Signed::positive(self.draft.apply(self.relation, &row)?))
    }

    /// The literal of a row beside the triples.
    fn mark(&mut self, mark: &Mark, variables: &[TermRef]) -> Result<Signed, Fault> {
        let row = self.row(mark.slots, variables)?;
        let relation = self.marking(mark.relation, row.len())?;
        Ok(Signed::positive(self.draft.apply(relation, &row)?))
    }

    /// A relation beside that of the triples. It is stated at its first use.
    fn marking(&mut self, relation: Relation, width: usize) -> Result<TermRef, Fault> {
        if let Some(&known) = self.marks.get(&relation) {
            return Ok(known);
        }
        let mut ty = self.draft.prop()?;
        for _ in 0..width {
            self.meter.reserve(1)?;
            ty = self.draft.arrow(self.ty, ty)?;
        }
        let symbol = self.draft.symbol(relation.name(), ty)?;
        if relation.is_stated() {
            self.draft.never_derive(symbol)?;
        }
        let stated = self.draft.constant(symbol)?;
        self.marks.insert(relation, stated);
        Ok(stated)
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

/// Reserves the reading of a term with its name.
fn priced(name: &str, meter: &mut dyn Meter) -> Result<(), Stop> {
    let lines = (name.len() as u64).div_ceil(64);
    meter.reserve(lines.saturating_add(1))
}

/// The names of the subject, the predicate and the object of a triple. Each
/// term that has a name of its own goes to `note`, those inside a triple term
/// included. A subject at fault comes with the number of triple terms it
/// lies in.
fn row<'a>(
    triple: &Triple<'a>,
    meter: &mut dyn Meter,
    note: &mut dyn FnMut(Term<'a>),
) -> Result<[String; 3], (Fault, usize)> {
    let object = object(triple.object, meter, note)?;
    let subject = named(triple.subject).ok_or((Fault::Graph(GraphFault::Subject), 0))?;
    let predicate = Term::Iri(triple.predicate);
    note(triple.subject);
    note(predicate);
    Ok([subject, name(predicate), object])
}

/// The name of an object. A triple term nests only by its object, so one
/// pass reads any depth.
fn object<'a>(
    mut object: Term<'a>,
    meter: &mut dyn Meter,
    note: &mut dyn FnMut(Term<'a>),
) -> Result<String, (Fault, usize)> {
    let mut text = String::new();
    let mut depth = 0;
    while let Term::Triple(inner) = object {
        depth += 1;
        let subject = named(inner.subject);
        let subject = subject.ok_or((Fault::Graph(GraphFault::Subject), depth))?;
        let predicate = Term::Iri(inner.predicate);
        meter.reserve(3).map_err(|stop| (stop.into(), depth))?;
        note(inner.subject);
        note(predicate);
        text.push('t');
        text.push_str(&subject);
        text.push_str(&name(predicate));
        object = inner.object;
    }
    note(object);
    text.push_str(&name(object));
    Ok(text)
}

/// The name of a term that can be a subject.
fn named(term: Term<'_>) -> Option<String> {
    match term {
        Term::Iri(_) | Term::Blank(_) => Some(name(term)),
        Term::Literal(_) | Term::Triple(_) => None,
    }
}

/// The name of the constant of a term that is no triple term.
///
/// A name opens with a letter for the kind of the term and holds each text
/// after its length, so no name is the start of another and two terms of
/// one name are equal. The name of a triple term is the letter `t` and the
/// names of its parts.
fn name(term: Term<'_>) -> String {
    let mut text = String::new();
    // Writing to a string does not fail.
    let _ = spell(term, &mut text);
    text
}

/// Writes the name of a term, or the first letter of that of a triple term.
fn spell(term: Term<'_>, text: &mut dyn fmt::Write) -> fmt::Result {
    let mut part = |kind: char, held: &str| write!(text, "{kind}{}:{held}", held.len());
    match term {
        Term::Iri(iri) => part('i', iri),
        Term::Blank(label) => part('b', label),
        Term::Literal(literal) => {
            part('l', literal.lexical)?;
            part('^', literal.datatype)?;
            match literal.language {
                Some(language) => part('@', language)?,
                None => part('-', "")?,
            }
            part(
                match literal.direction {
                    None => '-',
                    Some(Direction::LeftToRight) => '>',
                    Some(Direction::RightToLeft) => '<',
                },
                "",
            )
        }
        Term::Triple(_) => text.write_char('t'),
    }
}

/// The digest of the names that are written to it.
struct Names(Sha256);

impl fmt::Write for Names {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.update(text.as_bytes());
        Ok(())
    }
}

impl Names {
    /// Adds the names of the terms of a triple, as [`row`] gives them.
    /// Refuses a triple that [`row`] refuses.
    fn triple(&mut self, triple: &Triple<'_>) -> fmt::Result {
        self.resource(triple.subject)?;
        spell(Term::Iri(triple.predicate), self)?;
        let mut object = triple.object;
        while let Term::Triple(inner) = object {
            spell(object, self)?;
            self.resource(inner.subject)?;
            spell(Term::Iri(inner.predicate), self)?;
            object = inner.object;
        }
        spell(object, self)
    }

    fn resource(&mut self, term: Term<'_>) -> fmt::Result {
        match term {
            Term::Iri(_) | Term::Blank(_) => spell(term, self),
            Term::Literal(_) | Term::Triple(_) => Err(fmt::Error),
        }
    }
}
