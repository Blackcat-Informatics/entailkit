// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The triples and the counts of a checked closure or a checked chase.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of, key_bytes, lists_bytes};
use entailkit_datalog::Halt;
use entailkit_evidence::{Charge, Chase, ChaseStep, Closure, Meter, Mismatch, Step, Value};
use entailkit_ir::{PreparedTheory, Sign};
use entailkit_rdf::Term;
use entailkit_terms::{SymbolId, Term as Stored, TermError, TermId};

use crate::output::{Node, Triples, label, shared};
use crate::program::Program;
use crate::rules::Rule;

/// A rule that ran and what it added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fired {
    /// The rule.
    pub rule: Rule,
    /// The conclusions whose derivation in the closure ends with the rule,
    /// withheld ones included. A conclusion that several rules reach counts
    /// for one of them, so a rule with no conclusion of its own has zero.
    pub concluded: u64,
    /// The blank nodes the rule created. No other rule creates one of them,
    /// and no blank node of the graph takes the place of one.
    pub created: u64,
}

/// The conclusions that RDF 1.2 syntax cannot state.
///
/// Each follows from the graph under the rules that ran, and a conclusion
/// that rests on one is in the output when RDF can state it. A conclusion
/// is counted once, under the first field that fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Withheld {
    /// Those whose subject is a literal.
    pub literal_subject: u64,
    /// Those whose subject is a triple term.
    pub triple_term_subject: u64,
    /// Those whose predicate is no identifier.
    pub predicate: u64,
}

impl Withheld {
    /// Every withheld conclusion.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.literal_subject
            .saturating_add(self.triple_term_subject)
            .saturating_add(self.predicate)
    }
}

/// Where the triples of a closure come from.
///
/// The triples of the output are `graph`, `axioms` and every conclusion of
/// `fired`, less those `withheld`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    /// The number of distinct RDF triples in the graph. Triples that
    /// differ only in the ASCII case of a language tag count once.
    pub graph: u64,
    /// The axioms that the graph does not state.
    pub axioms: u64,
    /// Each rule that ran, in the order of [`Rule`].
    pub fired: Vec<Fired>,
    /// The conclusions that the output leaves out.
    pub withheld: Withheld,
}

/// What a closure gives a caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Results<'a> {
    /// The triples of the closure that RDF 1.2 syntax can state, the graph
    /// included, each once. Their order follows their content and not the
    /// order of the graph.
    pub triples: Triples<'a>,
    /// Where they come from.
    pub tally: Tally,
    /// Literal counts for D, absent for every other profile.
    pub datatypes: Option<crate::Boundary>,
}

impl<'a> Program<'a> {
    /// The RDF term of a constant in the admitted form of this program,
    /// or `None` for another term, including an internal relation symbol.
    ///
    /// # Errors
    ///
    /// Returns the term store error for a handle outside `theory`.
    pub fn rdf_term(
        &self,
        theory: &PreparedTheory,
        term: TermId,
    ) -> Result<Option<Term<'a>>, TermError> {
        let Stored::Const(symbol) = theory.terms().term(term)? else {
            return Ok(None);
        };
        let name = theory.terms().symbol_name(*symbol)?;
        Ok(self.terms.get(name).copied())
    }

    /// Reads the triples and the counts of a closure that a checker
    /// accepted for `theory`.
    ///
    /// `theory` is the theory prepared from [`Program::draft`] of this
    /// program. The caller holds this pairing, and the reading does not
    /// establish it: a closure of another program whose terms this program
    /// can name is read with the counts of this program.
    ///
    /// The reading reserves a step for each step of the derivation and four
    /// for each row, charged to [`Charge::Output`].
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation, and
    /// [`Halt::Failed`] for a closure with a row or a rule that this program
    /// cannot name.
    pub fn results(
        &self,
        theory: &PreparedTheory,
        closure: &Closure,
        meter: &mut dyn Meter,
    ) -> Result<Results<'a>, Halt> {
        meter.attribute(Charge::Output);
        let mut reading = Reading::open(self, theory, Vec::new(), meter)?;
        for step in &closure.derivation.steps {
            meter.reserve(1)?;
            match step {
                Step::Claim(claim) => reading.claim(*claim)?,
                Step::Rule { rule, .. } => reading.fired(*rule)?.concluded += 1,
            }
        }
        for table in &closure.interpretation.tables {
            if (table.sign, table.relation) != (Sign::Positive, reading.relation) {
                continue;
            }
            for row in &table.rows {
                meter.reserve(4)?;
                let &[subject, predicate, object] = &**row else {
                    return Err(FOREIGN);
                };
                let values = [subject, predicate, object].map(Value::Constant);
                reading.row(&values, meter)?;
            }
        }
        Ok(reading.close(meter))
    }

    /// Reads the triples and the counts of a chase that a checker accepted
    /// for `theory`. Each witness is a new blank node.
    ///
    /// `theory` is the theory prepared from [`Program::draft`] of this
    /// program. The caller holds this pairing, and the reading does not
    /// establish it: a chase of another program whose terms this program
    /// can name is read with the counts and the labels of this program.
    ///
    /// The label of a node is a function of its rule, of the terms it was
    /// created for and of the labels of the graph. It differs from every
    /// label of the graph, those inside a triple term included.
    ///
    /// The reading reserves a step for each witness, for each value it was
    /// created for and for each step of the chase, and four for each triple,
    /// charged to [`Charge::Output`].
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation, and
    /// [`Halt::Failed`] for a chase with a row or a rule that this program
    /// cannot name.
    pub fn chased(
        &self,
        theory: &PreparedTheory,
        chase: &Chase,
        meter: &mut dyn Meter,
    ) -> Result<Results<'a>, Halt> {
        meter.attribute(Charge::Output);
        for witness in &chase.witnesses {
            meter.reserve(1_u64.saturating_add(witness.frontier.len() as u64))?;
        }
        let count = chase.witnesses.len();
        let widest = chase.witnesses.iter().map(|held| held.frontier.len()).max();
        let named = bytes_of::<Digest>(widest.unwrap_or(0).saturating_add(3));
        let mut scratch = Scratch::default();
        scratch.hold(
            bytes_of::<Digest>(count)
                .saturating_add(named.saturating_mul(3))
                .saturating_add(key_bytes(named)),
            meter,
        )?;
        meter.hold(Quantity::Memory, bytes_of::<Arc<str>>(count))?;
        let identities = chase.witness_identities(theory).map_err(Halt::Failed)?;
        let mut labels = Vec::with_capacity(count);
        for identity in &identities {
            labels.push(label(identity, &self.labels, meter)?);
        }
        drop(identities);
        scratch.end(meter);
        let mut reading = Reading::open(self, theory, labels, meter)?;
        for step in &chase.steps {
            meter.reserve(1)?;
            match step {
                ChaseStep::Claim(claim) => reading.claim(*claim)?,
                ChaseStep::Rule { rule, .. } => reading.fired(*rule)?.concluded += 1,
                ChaseStep::Trigger {
                    rule, witnesses, ..
                } => reading.fired(*rule)?.created += witnesses.len() as u64,
                ChaseStep::Head { trigger, atom } => {
                    let Some(ChaseStep::Trigger { rule, .. }) = at(&chase.steps, *trigger) else {
                        return Err(FOREIGN);
                    };
                    let law = at(theory.rules(), *rule).ok_or(FOREIGN)?;
                    let atom = at(&law.head, *atom).ok_or(FOREIGN)?;
                    if atom.relation == reading.relation {
                        reading.fired(*rule)?.concluded += 1;
                    }
                }
            }
        }
        for table in &chase.tables {
            if (table.sign, table.relation) != (Sign::Positive, reading.relation) {
                continue;
            }
            for row in &table.rows {
                meter.reserve(4)?;
                reading.row(&row.values, meter)?;
            }
        }
        Ok(reading.close(meter))
    }
}

const FOREIGN: Halt = Halt::Failed(Mismatch::Foreign);

/// The entry of a list at a position that evidence names.
fn at<T>(entries: &[T], position: u32) -> Option<&T> {
    let place = usize::try_from(position).ok()?;
    entries.get(place)
}

/// The counts and the triples read so far.
struct Reading<'p, 'a> {
    program: &'p Program<'a>,
    theory: &'p PreparedTheory,
    /// The relation of the triples.
    relation: SymbolId,
    /// The rule that each clause of the theory states.
    clauses: Vec<Rule>,
    /// The label of each witness.
    labels: Vec<Arc<str>>,
    known: BTreeMap<Value, Node<'a>>,
    results: Results<'a>,
    /// The memory of what the results do not keep.
    memory: Scratch,
}

impl<'p, 'a> Reading<'p, 'a> {
    fn open(
        program: &'p Program<'a>,
        theory: &'p PreparedTheory,
        labels: Vec<Arc<str>>,
        meter: &mut dyn Meter,
    ) -> Result<Self, Halt> {
        let rules = program.profile.rules();
        meter.hold(Quantity::Memory, bytes_of::<Fired>(rules.len()))?;
        let mut memory = Scratch::default();
        memory.hold(
            lists_bytes::<Rule>(1, program.profile.clauses().count()),
            meter,
        )?;
        let fired = |&rule: &Rule| Fired {
            rule,
            concluded: 0,
            created: 0,
        };
        Ok(Self {
            program,
            theory,
            relation: Program::relation(theory).map_err(Halt::Failed)?,
            clauses: program
                .profile
                .clauses()
                .map(|clause| clause.rule)
                .collect(),
            labels,
            memory,
            known: BTreeMap::new(),
            results: Results {
                triples: Triples::default(),
                datatypes: program.datatypes,
                tally: Tally {
                    graph: 0,
                    axioms: 0,
                    fired: program.profile.rules().iter().map(fired).collect(),
                    withheld: Withheld::default(),
                },
            },
        })
    }

    /// Counts a claim. Only a claim about a triple counts.
    fn claim(&mut self, claim: u32) -> Result<(), Halt> {
        let stated = at(self.theory.claims(), claim).ok_or(FOREIGN)?;
        let tally = &mut self.results.tally;
        if u64::from(claim) < self.program.stated {
            tally.graph += 1;
        } else if stated.content.relation == self.relation {
            tally.axioms += 1;
        }
        Ok(())
    }

    /// The counts of the rule that a clause of the theory states.
    fn fired(&mut self, clause: u32) -> Result<&mut Fired, Halt> {
        let rule = *at(&self.clauses, clause).ok_or(FOREIGN)?;
        let mut fired = self.results.tally.fired.iter_mut();
        fired.find(|fired| fired.rule == rule).ok_or(FOREIGN)
    }

    /// Adds the triple of a row, or counts it as withheld.
    fn row(&mut self, row: &[Value], meter: &mut dyn Meter) -> Result<(), Halt> {
        let &[subject, predicate, object] = row else {
            return Err(FOREIGN);
        };
        let (subject, predicate) = (self.node(subject, meter)?, self.node(predicate, meter)?);
        let withheld = &mut self.results.tally.withheld;
        match (subject, predicate) {
            (Node::Given(Term::Literal(_)), _) => withheld.literal_subject += 1,
            (Node::Given(Term::Triple(_)), _) => withheld.triple_term_subject += 1,
            (subject, Node::Given(Term::Iri(predicate))) => {
                let object = self.node(object, meter)?;
                let triples = &mut self.results.triples;
                triples.push(subject, predicate, object, meter)?;
            }
            _ => withheld.predicate += 1,
        }
        Ok(())
    }

    fn node(&mut self, value: Value, meter: &mut dyn Meter) -> Result<Node<'a>, Halt> {
        if let Some(node) = self.known.get(&value) {
            return Ok(node.clone());
        }
        let node = match value {
            Value::Witness(witness) => {
                Node::Blank(at(&self.labels, witness).ok_or(FOREIGN)?.clone())
            }
            // No rule of a program builds a triple term.
            #[cfg(feature = "construction-exercise")]
            Value::Quoted(_) => return Err(FOREIGN),
            Value::Constant(term) => {
                let term = self.program.rdf_term(self.theory, term)?.ok_or(FOREIGN)?;
                if let Term::Blank(label) = term {
                    meter.hold(Quantity::Memory, shared(label))?;
                }
                Node::new(term)
            }
        };
        self.memory
            .enter::<(Value, Node<'_>), _>(self.known.len(), meter)?;
        self.known.insert(value, node.clone());
        Ok(node)
    }

    fn close(self, meter: &mut dyn Meter) -> Results<'a> {
        let Self {
            results,
            labels,
            memory,
            ..
        } = self;
        meter.release(Quantity::Memory, bytes_of::<Arc<str>>(labels.capacity()));
        memory.end(meter);
        results
    }
}
