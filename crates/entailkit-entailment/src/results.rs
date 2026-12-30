// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The triples and the counts of a checked closure or a checked chase.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::iter::repeat_n;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of, grow, key_bytes, lists_bytes};
use entailkit_datalog::Halt;
use entailkit_evidence::{Charge, Chase, ChaseStep, Closure, Meter, Mismatch, Step, Value};
use entailkit_ir::{Operand, PreparedTheory, Sign};
use entailkit_rdf::{Term, Triple};
use entailkit_terms::{SymbolId, Term as Stored, TermError, TermId};

use crate::output::{Node, Triples, label, shared};
use crate::program::{Laws, Program, content};
use crate::rules::{Profile, Relation, Rule};

/// A rule that ran and what it added.
///
/// `R` names the rule: a [`Rule`] of a profile, or the position of a rule of
/// a caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fired<R = Rule> {
    /// The rule.
    pub rule: R,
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

/// The checked derivation of one false head. The step has the rule's
/// substitution and links to all matched premises, including list proofs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clash {
    /// The violated rule.
    pub rule: Rule,
    /// Position in the certificate's derivation.
    pub step: u32,
}

/// A triple in the checked derivation of a clash. A premise can have
/// a literal subject or a non-IRI predicate even when RDF syntax would
/// withhold that triple from the projected graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Matched<'a> {
    /// The step concluding this triple in the certificate.
    pub step: u32,
    /// Subject, predicate and object in order.
    pub terms: [Term<'a>; 3],
}

/// Where the triples of a closure come from.
///
/// A rule can conclude a triple or a violation. Internal list proofs
/// contribute neither. The output excludes violations, withheld triples
/// and built-ins omitted by the selected projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally<R = Rule> {
    /// The number of distinct RDF triples in the graph. Triples that
    /// differ only in the ASCII case of a language tag count once.
    pub graph: u64,
    /// New RDF triples solely in the reserved vocabularies or stating
    /// reflexive equality, including any omitted by the projection.
    pub builtins: u64,
    /// New RDF triples on domain terms, excluding reflexive equality.
    pub domain: u64,
    /// How many built-in consequences the caller left out.
    pub omitted: u64,
    /// The axioms that the graph does not state.
    pub axioms: u64,
    /// Each rule that ran, in the order of [`Rule`] or of the caller.
    pub fired: Vec<Fired<R>>,
    /// The conclusions that the output leaves out.
    pub withheld: Withheld,
}

/// What a closure gives a caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Results<'a, R = Rule> {
    /// The triples of the closure that RDF 1.2 syntax can state, the graph
    /// included, each once. Their order follows their content. A refusal
    /// leaves this collection empty and names the checked clash.
    pub triples: Triples<'a>,
    /// Where they come from.
    pub tally: Tally<R>,
    /// A checked contradiction, which prevents delivery of an RDF closure.
    /// Only a profile has a rule that can report one.
    pub clash: Option<Clash>,
    /// All triple premises of the clash, including their triple ancestors.
    pub matched: Vec<Matched<'a>>,
    /// Literal counts for D and OWL RL, absent for every other profile and
    /// for the rules of a caller.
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

    /// Find the checked false head to report. If several rules fire,
    /// prefer the first in rule order, including equality and difference
    /// before the incompatible type induced by substitution.
    ///
    /// The caller must first check the entire closure of [`Program::root`].
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] at a ceiling and [`Halt::Failed`] when
    /// the derivation names an unknown clause.
    pub fn clash(
        theory: &PreparedTheory,
        closure: &Closure,
        meter: &mut dyn Meter,
    ) -> Result<Option<Clash>, Halt> {
        let Some(violation) = theory.terms().named(Relation::Violation.name()) else {
            return Ok(None);
        };
        let offset = Profile::OwlRl.clauses().count();
        let mut found: Option<Clash> = None;
        for (position, step) in closure.derivation.steps.iter().enumerate() {
            meter.reserve(1)?;
            let Step::Rule { rule, .. } = step else {
                continue;
            };
            let head = at(theory.rules(), *rule)
                .and_then(entailkit_ir::Rule::definite_head)
                .ok_or(FOREIGN)?;
            if head.relation != violation {
                continue;
            }
            let index = usize::try_from(*rule)
                .ok()
                .and_then(|n| n.checked_sub(offset))
                .ok_or(FOREIGN)?;
            let law = Profile::OwlRl.laws().get(index).ok_or(FOREIGN)?;
            if law.head.relation != Relation::Violation {
                return Err(FOREIGN);
            }
            let rule = law.rule.ok_or(FOREIGN)?;
            if found.is_none_or(|prior| {
                rule == Rule::EqDiff1 || (prior.rule != Rule::EqDiff1 && rule < prior.rule)
            }) {
                found = Some(Clash {
                    rule,
                    step: u32::try_from(position).map_err(|_error| FOREIGN)?,
                });
            }
        }
        Ok(found)
    }

    /// Reads the triples and the counts of a closure that a checker
    /// accepted for `theory`.
    ///
    /// `theory` is the theory prepared from [`Program::draft`] of this
    /// program. The caller holds this pairing, and the reading does not
    /// establish it: a closure of another program whose terms this program
    /// can name is read with the counts of this program.
    ///
    /// The reading reserves a step for each step of the derivation. When
    /// `theory` names the violation relation, [`Program::clash`] reserves one
    /// more step for each step of the derivation. A clash ends the reading
    /// after its premises are traced: a step for each step up to the clash, a
    /// step for each premise of each needed rule step, and four for each
    /// needed step that concludes a triple of the reading. Without a clash,
    /// the reading reserves four for each row. All of it is charged to
    /// [`Charge::Output`].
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
        let mut reading = Reading::of_profile(self, theory, Vec::new(), meter)?;
        reading.results.clash = Self::clash(theory, closure, meter)?;
        reading.closed(closure, meter)
    }

    /// Reads the triples and the counts of a closure that a checker accepted
    /// for `theory`, of a program that [`Program::of_rules`] read. A count
    /// names its rule by position.
    ///
    /// The pairing of the program and the theory, the steps and the withheld
    /// conclusions are those of [`Program::results`].
    ///
    /// # Errors
    ///
    /// Returns the [`Halt`] of [`Program::results`], and a failed one for a
    /// program of a profile.
    pub fn ruled(
        &self,
        theory: &PreparedTheory,
        closure: &Closure,
        meter: &mut dyn Meter,
    ) -> Result<Results<'a, u32>, Halt> {
        meter.attribute(Charge::Output);
        Reading::of_rules(self, theory, meter)?.closed(closure, meter)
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
    /// created for, for each step of the chase and for each triple term that a
    /// rule built and each image of one, and four for each triple, charged to
    /// [`Charge::Output`].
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
        let mut reading = Reading::of_profile(self, theory, labels, meter)?;
        for step in &chase.steps {
            meter.reserve(1)?;
            match step {
                ChaseStep::Claim(claim) => reading.claim(*claim)?,
                ChaseStep::Rule { rule, .. } => reading.concluded(*rule, 0)?,
                ChaseStep::Trigger {
                    rule, witnesses, ..
                } => reading.fired(*rule)?.created += witnesses.len() as u64,
                ChaseStep::Head { trigger, atom } => {
                    let Some(ChaseStep::Trigger { rule, .. }) = at(&chase.steps, *trigger) else {
                        return Err(FOREIGN);
                    };
                    reading.concluded(*rule, *atom)?;
                }
            }
        }
        reading.built(chase, meter)?;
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
struct Reading<'p, 'a, R> {
    program: &'p Program<'a>,
    theory: &'p PreparedTheory,
    /// The relation of the triples.
    relation: SymbolId,
    /// The rule that each clause of the theory states.
    /// `None` stands for a clause that only builds an internal list proof,
    /// which no rule counts.
    clauses: Vec<Option<R>>,
    /// The triples of the graph under OWL RL, which either projection keeps.
    stated: BTreeSet<[TermId; 3]>,
    /// The label of each witness.
    labels: Vec<Arc<str>>,
    known: BTreeMap<Value, Node<'a>>,
    results: Results<'a, R>,
    /// The memory of what the results do not keep.
    memory: Scratch,
}

/// What names a rule in the counts of a program.
trait Named: Copy {
    /// The counts of the rule.
    fn among(self, fired: &mut [Fired<Self>]) -> Option<&mut Fired<Self>>;
}

impl Named for Rule {
    fn among(self, fired: &mut [Fired]) -> Option<&mut Fired> {
        fired.iter_mut().find(|fired| fired.rule == self)
    }
}

/// The position of a rule of a caller, which is that of its counts.
impl Named for u32 {
    fn among(self, fired: &mut [Fired<Self>]) -> Option<&mut Fired<Self>> {
        fired.get_mut(usize::try_from(self).ok()?)
    }
}

impl<'p, 'a> Reading<'p, 'a, Rule> {
    fn of_profile(
        program: &'p Program<'a>,
        theory: &'p PreparedTheory,
        labels: Vec<Arc<str>>,
        meter: &mut dyn Meter,
    ) -> Result<Self, Halt> {
        let Laws::Profile(profile) = program.laws else {
            return Err(FOREIGN);
        };
        let laws = profile.laws();
        let named = profile.stated(program.levels).map(Some);
        let count = profile.stated(program.levels).count();
        let clauses = (
            count.saturating_add(laws.len()),
            named.chain(laws.iter().map(|law| law.rule)),
        );
        let rules = profile.rules().iter().copied();
        Self::open(program, theory, labels, rules, clauses, meter)
    }

    /// Reads each triple term that the rules built. The images of a triple
    /// term of the graph name it, and the parts say where its new node is.
    fn built(&mut self, chase: &Chase, meter: &mut dyn Meter) -> Result<(), Halt> {
        let Laws::Profile(profile) = self.program.laws else {
            return Err(FOREIGN);
        };
        let count = chase.quoted.len();
        let mut scratch = Scratch::default();
        scratch.hold(
            bytes_of::<Option<&Triple<'_>>>(count).saturating_add(bytes_of::<(usize, u32)>(count)),
            meter,
        )?;
        let mut sources = alloc::vec![None; count];
        for rebuild in profile.rebuilds() {
            let relation = self.theory.terms().named(rebuild.image.name());
            let tables = chase.tables.iter();
            let tables = tables.filter(|table| Some(table.relation) == relation);
            for row in tables.flat_map(|table| &table.rows) {
                meter.reserve(1)?;
                let [Value::Constant(whole), Value::Quoted(built)] = *row.values else {
                    return Err(FOREIGN);
                };
                let source = match self.program.rdf_term(self.theory, whole)? {
                    Some(Term::Triple(within)) => within,
                    Some(Term::Built(built)) => built.within,
                    _ => return Err(FOREIGN),
                };
                let place = usize::try_from(built).ok();
                let place = place.and_then(|place| sources.get_mut(place));
                *place.ok_or(FOREIGN)? = Some(source);
            }
        }
        let mut nodes: Vec<(usize, u32)> = Vec::with_capacity(count);
        for ((place, [_, _, object]), source) in (0_u32..).zip(&chase.quoted).zip(sources) {
            meter.reserve(1)?;
            let (depth, witness) = match *object {
                Value::Witness(witness) => (0, witness),
                Value::Quoted(inner) => {
                    let &(depth, witness) = at(&nodes, inner).ok_or(FOREIGN)?;
                    (depth + 1, witness)
                }
                Value::Constant(_) => return Err(FOREIGN),
            };
            nodes.push((depth, witness));
            let label = at(&self.labels, witness).ok_or(FOREIGN)?.clone();
            let node = Node::Built(source.ok_or(FOREIGN)?, depth, label);
            self.memory
                .enter::<(Value, Node<'_>), _>(self.known.len(), meter)?;
            self.known.insert(Value::Quoted(place), node);
        }
        scratch.end(meter);
        Ok(())
    }
}

impl<'p, 'a> Reading<'p, 'a, u32> {
    /// A head of several frames states one clause of the theory for each, in
    /// their order.
    fn of_rules(
        program: &'p Program<'a>,
        theory: &'p PreparedTheory,
        meter: &mut dyn Meter,
    ) -> Result<Self, Halt> {
        let Laws::Rif(rules) = program.laws else {
            return Err(FOREIGN);
        };
        let rules = rules.rules();
        let count = u32::try_from(rules.len()).ok().ok_or(FOREIGN)?;
        let clauses = (0..count).zip(rules);
        let clauses = clauses.flat_map(|(at, rule)| repeat_n(Some(at), rule.head.len()));
        let clauses = (theory.rules().len(), clauses);
        // The reading takes a step for each rule, whose counts it opens.
        meter.reserve(u64::from(count))?;
        Self::open(program, theory, Vec::new(), 0..count, clauses, meter)
    }
}

impl<'p, 'a, R: Named> Reading<'p, 'a, R> {
    fn open(
        program: &'p Program<'a>,
        theory: &'p PreparedTheory,
        labels: Vec<Arc<str>>,
        rules: impl ExactSizeIterator<Item = R>,
        (count, clauses): (usize, impl Iterator<Item = Option<R>>),
        meter: &mut dyn Meter,
    ) -> Result<Self, Halt> {
        meter.hold(Quantity::Memory, bytes_of::<Fired<R>>(rules.len()))?;
        let mut memory = Scratch::default();
        memory.hold(lists_bytes::<Option<R>>(1, count), meter)?;
        let fired = |rule| Fired {
            rule,
            concluded: 0,
            created: 0,
        };
        Ok(Self {
            program,
            theory,
            relation: Program::relation(theory).map_err(Halt::Failed)?,
            clauses: clauses.collect(),
            stated: BTreeSet::new(),
            labels,
            memory,
            known: BTreeMap::new(),
            results: Results {
                triples: Triples::default(),
                datatypes: program.datatypes,
                clash: None,
                matched: Vec::new(),
                tally: Tally {
                    graph: 0,
                    builtins: 0,
                    domain: 0,
                    omitted: 0,
                    axioms: 0,
                    fired: rules.map(fired).collect(),
                    withheld: Withheld::default(),
                },
            },
        })
    }

    /// Reads the steps and the rows of a closure to the end. A clash ends the
    /// reading at its premises, before any row.
    fn closed(mut self, closure: &Closure, meter: &mut dyn Meter) -> Result<Results<'a, R>, Halt> {
        let clash = self.results.clash;
        let projects =
            clash.is_none() && matches!(self.program.laws, Laws::Profile(held) if held.is_rl());
        for step in &closure.derivation.steps {
            meter.reserve(1)?;
            match step {
                Step::Claim(claim) => {
                    self.claim(*claim)?;
                    if projects && u64::from(*claim) < self.program.stated {
                        self.remember(*claim, meter)?;
                    }
                }
                Step::Rule { rule, .. } => {
                    if !matches!(at(&self.clauses, *rule), Some(None)) {
                        self.fired(*rule)?.concluded += 1;
                    }
                }
            }
        }
        if let Some(clash) = clash {
            self.trace(clash, closure, meter)?;
            return Ok(self.close(meter));
        }
        for table in &closure.interpretation.tables {
            if (table.sign, table.relation) != (Sign::Positive, self.relation) {
                continue;
            }
            for row in &table.rows {
                meter.reserve(4)?;
                let &[subject, predicate, object] = &**row else {
                    return Err(FOREIGN);
                };
                let values = [subject, predicate, object].map(Value::Constant);
                self.row(&values, meter)?;
            }
        }
        Ok(self.close(meter))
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
    fn fired(&mut self, clause: u32) -> Result<&mut Fired<R>, Halt> {
        let rule = at(&self.clauses, clause).copied().flatten();
        let rule = rule.ok_or(FOREIGN)?;
        rule.among(&mut self.results.tally.fired).ok_or(FOREIGN)
    }

    /// Counts a conclusion of a clause, by its place in the head. Only one
    /// about a triple counts.
    fn concluded(&mut self, clause: u32, atom: u32) -> Result<(), Halt> {
        let law = at(self.theory.rules(), clause).ok_or(FOREIGN)?;
        let atom = at(&law.head, atom).ok_or(FOREIGN)?;
        if atom.relation == self.relation {
            self.fired(clause)?.concluded += 1;
        }
        Ok(())
    }

    /// Walk the proof backwards once. A shared ancestor contributes
    /// one step, whatever the number of paths that use it.
    fn trace(
        &mut self,
        clash: Clash,
        closure: &Closure,
        meter: &mut dyn Meter,
    ) -> Result<(), Halt> {
        let steps = &closure.derivation.steps;
        let last = usize::try_from(clash.step).map_err(|_error| FOREIGN)?;
        let prefix = steps.get(..=last).ok_or(FOREIGN)?;
        meter.reserve(prefix.len() as u64)?;
        self.memory.hold(bytes_of::<bool>(prefix.len()), meter)?;
        let mut needed = alloc::vec![false; prefix.len()];
        needed[last] = true;
        for (position, step) in prefix.iter().enumerate().rev() {
            if !needed[position] {
                continue;
            }
            let (atom, values): (_, &[TermId]) = match step {
                Step::Claim(claim) => (
                    &at(self.theory.claims(), *claim).ok_or(FOREIGN)?.content,
                    &[],
                ),
                Step::Rule {
                    rule,
                    substitution,
                    premises,
                } => {
                    meter.reserve(premises.len() as u64)?;
                    for &premise in premises {
                        let index = usize::try_from(premise).map_err(|_error| FOREIGN)?;
                        *needed[..position].get_mut(index).ok_or(FOREIGN)? = true;
                    }
                    let law = at(self.theory.rules(), *rule).ok_or(FOREIGN)?;
                    (law.definite_head().ok_or(FOREIGN)?, substitution)
                }
            };
            if atom.relation != self.relation {
                continue;
            }
            meter.reserve(4)?;
            let Stored::App { arguments, .. } = self.theory.terms().term(atom.term)? else {
                return Err(FOREIGN);
            };
            let &[s, p, o] = arguments.as_ref() else {
                return Err(FOREIGN);
            };
            let width = u32::try_from(values.len()).map_err(|_error| FOREIGN)?;
            let term = |slot| {
                let id = match self.theory.operand(slot, width)?.ok_or(FOREIGN)? {
                    Operand::Constant(id) => id,
                    Operand::Variable(v) => *at(values, v).ok_or(FOREIGN)?,
                };
                self.program.rdf_term(self.theory, id)?.ok_or(FOREIGN)
            };
            grow(&mut self.results.matched, 1, meter)?;
            self.results.matched.push(Matched {
                step: u32::try_from(position).map_err(|_error| FOREIGN)?,
                terms: [term(s)?, term(p)?, term(o)?],
            });
        }
        self.results.matched.reverse();
        Ok(())
    }

    /// Keeps the row of a triple of the graph, which no projection omits.
    fn remember(&mut self, claim: u32, meter: &mut dyn Meter) -> Result<(), Halt> {
        let atom = &at(self.theory.claims(), claim).ok_or(FOREIGN)?.content;
        let Stored::App { arguments, .. } = self.theory.terms().term(atom.term)? else {
            return Err(FOREIGN);
        };
        let row = arguments.as_ref().try_into().map_err(|_error| FOREIGN)?;
        self.memory
            .enter::<[TermId; 3], _>(self.stated.len(), meter)?;
        self.stated.insert(row);
        Ok(())
    }

    /// Counts a new triple under OWL RL as built-in or domain, and returns
    /// whether the projection leaves it out. Other rules count neither.
    fn omit(
        &mut self,
        row: &[Value],
        subject: &Node<'_>,
        predicate: &str,
        object: &Node<'_>,
    ) -> Result<bool, Halt> {
        let Laws::Profile(profile) = self.program.laws else {
            return Ok(false);
        };
        if !profile.is_rl() {
            return Ok(false);
        }
        let &[Value::Constant(s), Value::Constant(p), Value::Constant(o)] = row else {
            return Err(FOREIGN);
        };
        if self.stated.contains(&[s, p, o]) {
            return Ok(false);
        }
        let tally = &mut self.results.tally;
        let reflexive = predicate == "http://www.w3.org/2002/07/owl#sameAs" && s == o;
        let reserved =
            |node: &Node<'_>| matches!(node, Node::Given(Term::Iri(name)) if builtin(name));
        if reflexive || (reserved(subject) && builtin(predicate) && reserved(object)) {
            tally.builtins += 1;
            if profile == Profile::OwlRlDomain {
                tally.omitted += 1;
                return Ok(true);
            }
        } else {
            tally.domain += 1;
        }
        Ok(false)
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
            (Node::Given(term), _) if content(term).is_some() => withheld.triple_term_subject += 1,
            (Node::Built(..), _) => withheld.triple_term_subject += 1,
            (subject, Node::Given(Term::Iri(predicate))) => {
                let object = self.node(object, meter)?;
                if self.omit(row, &subject, predicate, &object)? {
                    return Ok(());
                }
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
            // Each triple term that a rule built is known before the rows.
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

    fn close(self, meter: &mut dyn Meter) -> Results<'a, R> {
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

fn builtin(iri: &str) -> bool {
    [
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#",
        "http://www.w3.org/2000/01/rdf-schema#",
        "http://www.w3.org/2002/07/owl#",
        "http://www.w3.org/2001/XMLSchema#",
    ]
    .iter()
    .any(|prefix| iri.starts_with(prefix))
}
