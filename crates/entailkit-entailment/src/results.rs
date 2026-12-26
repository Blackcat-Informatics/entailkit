// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The triples and the counts of a checked closure.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use entailkit_datalog::Halt;
use entailkit_evidence::{Charge, Closure, Meter, Mismatch, Step};
use entailkit_ir::{PreparedTheory, Sign};
use entailkit_rdf::{Term, Triple};
use entailkit_terms::{Term as Stored, TermId};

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
    /// The triples of the graph that differ in their text. Two triples that
    /// differ only in the case of a language tag count as two.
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
    pub triples: Vec<Triple<'a>>,
    /// Where they come from.
    pub tally: Tally,
}

impl<'a> Program<'a> {
    /// Reads the triples and the counts of a closure that a checker
    /// accepted for `theory`.
    ///
    /// The reading reserves a step for each step of the derivation and four
    /// for each row, charged to [`Charge::Output`].
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation, and
    /// [`Halt::Failed`] for a closure that is not of this program.
    pub fn results(
        &self,
        theory: &PreparedTheory,
        closure: &Closure,
        meter: &mut dyn Meter,
    ) -> Result<Results<'a>, Halt> {
        meter.attribute(Charge::Output);
        let foreign = Halt::Failed(Mismatch::Foreign);
        let relation = Self::relation(theory).map_err(Halt::Failed)?;
        let clauses: Vec<Rule> = self.profile.clauses().map(|clause| clause.rule).collect();
        let mut tally = Tally {
            graph: 0,
            axioms: 0,
            fired: Vec::new(),
            withheld: Withheld::default(),
        };
        let mut concluded: BTreeMap<Rule, u64> = BTreeMap::new();
        for step in &closure.derivation.steps {
            meter.reserve(1)?;
            match step {
                Step::Claim(claim) if u64::from(*claim) < self.stated => tally.graph += 1,
                Step::Claim(_) => tally.axioms += 1,
                Step::Rule { rule, .. } => {
                    let place = usize::try_from(*rule).ok();
                    let rule = place.and_then(|at| clauses.get(at)).ok_or(foreign)?;
                    *concluded.entry(*rule).or_default() += 1;
                }
            }
        }
        let count = |&rule: &Rule| Fired {
            rule,
            concluded: concluded.get(&rule).copied().unwrap_or(0),
        };
        tally.fired = self.profile.rules().iter().map(count).collect();

        let mut known: BTreeMap<TermId, Term<'a>> = BTreeMap::new();
        let mut term = |id: TermId| -> Result<Term<'a>, Halt> {
            if let Some(&term) = known.get(&id) {
                return Ok(term);
            }
            let Stored::Const(symbol) = theory.terms().term(id)? else {
                return Err(foreign);
            };
            let name = theory.terms().symbol_name(*symbol)?;
            let term = *self.terms.get(name).ok_or(foreign)?;
            known.insert(id, term);
            Ok(term)
        };
        let mut triples = Vec::new();
        let tables = closure.interpretation.tables.iter();
        let tables =
            tables.filter(|table| (table.sign, table.relation) == (Sign::Positive, relation));
        for row in tables.flat_map(|table| &table.rows) {
            meter.reserve(4)?;
            let &[subject, predicate, object] = &**row else {
                return Err(foreign);
            };
            let withheld = &mut tally.withheld;
            match (term(subject)?, term(predicate)?) {
                (Term::Literal(_), _) => withheld.literal_subject += 1,
                (Term::Triple(_), _) => withheld.triple_term_subject += 1,
                (subject @ (Term::Iri(_) | Term::Blank(_)), Term::Iri(predicate)) => {
                    triples.push(Triple {
                        subject,
                        predicate,
                        object: term(object)?,
                    });
                }
                _ => withheld.predicate += 1,
            }
        }
        Ok(Results { triples, tally })
    }
}
