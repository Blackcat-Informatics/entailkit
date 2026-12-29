// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The evidence of a completed chase, and the obligations of its check.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::fmt;

use entailkit_core::{Digest, Domain, KeyWriter};
use entailkit_ir::{PreparedTheory, Sign};
use entailkit_terms::{SymbolId, TermId};
use thin_rust_error::{ErrorValue, StructuredError};

use crate::certificate::TerminationCertificate;
use crate::identity::{VERSION, at, content, set};
use crate::mismatch::Mismatch;
use crate::proof::proof_size;

/// The field that opens the key of a chase about a question, and of one
/// about none.
const ASKED: u64 = 6;
const UNASKED: u64 = 16;
/// The field that opens the key of each kind of step.
const CLAIM: u64 = 7;
const RULE: u64 = 8;
const TRIGGER: u64 = 9;
const HEAD: u64 = 10;

/// A value of a row of a chase.
///
/// A witness is a value of its own kind. No term of a theory is one, so a
/// witness cannot be taken for a constant of the input, whatever the names
/// of the constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Value {
    /// A constant of the theory.
    Constant(TermId),
    /// The witness at this position of the witness list of the evidence.
    Witness(u32),
    /// The triple term at this position of the list of triple terms of the
    /// evidence, which a rule built. A triple term that a constant of the
    /// theory names is that constant and never this. Equal triple terms are
    /// therefore equal values.
    #[cfg(feature = "construction-exercise")]
    Quoted(u32),
}

/// An individual that a chase created for one existential variable of one
/// rule and one choice of the values its body shares with its head.
///
/// The three name the witness: one rule, variable and frontier have one
/// witness, whichever way the body holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Witness {
    /// The position of the rule in the theory.
    pub rule: u32,
    /// The ordinal of the variable among the existential variables of the
    /// rule.
    pub variable: u32,
    /// The value of each universal variable that the head uses, in the
    /// order of the variable list of the rule. A witness here is earlier in
    /// the list.
    pub frontier: Box<[Value]>,
}

/// One step of a chase.
///
/// A step states how a row or a firing is obtained and not the row itself.
/// A checker reconstructs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChaseStep {
    /// The content of the claim at this position of the theory.
    Claim(u32),
    /// The head of a rule with no existential variable.
    Rule {
        /// The position of the rule in the theory.
        rule: u32,
        /// One value for each variable of the rule, in order.
        substitution: Box<[Value]>,
        /// One earlier step for each body literal, in body order.
        premises: Box<[u32]>,
    },
    /// The firing of a rule with existential variables. It concludes no row
    /// by itself: its [`ChaseStep::Head`] steps do.
    Trigger {
        /// The position of the rule in the theory.
        rule: u32,
        /// One value for each universal variable of the rule, in order.
        substitution: Box<[Value]>,
        /// The witness of each existential variable, in order, by its
        /// position in the witness list.
        witnesses: Box<[u32]>,
        /// One earlier step for each body literal, in body order.
        premises: Box<[u32]>,
    },
    /// One atom of the head of an earlier firing. An atom that is a row
    /// already has no step.
    Head {
        /// The firing.
        trigger: u32,
        /// The position of the atom in the head of its rule.
        atom: u32,
    },
}

/// A row with the pass of the chase that added it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseRow {
    /// The values, one for each operand of the relation.
    pub values: Box<[Value]>,
    /// The pass. Pass zero closes the claims under the rules with no
    /// existential variable. Each later pass adds the heads of the triggers
    /// that fired and closes the rows again.
    pub pass: u32,
}

/// The rows of one relation that hold with one sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseTable {
    /// The sign the rows hold with.
    pub sign: Sign,
    /// The relation.
    pub relation: SymbolId,
    /// The rows.
    pub rows: Box<[ChaseRow]>,
}

/// A completed chase of a whole theory from the claims in force.
///
/// It proposes that the rows are a model of the claims and the rules that
/// sound firings reach: every row has a step, and no trigger is active. Every
/// interpretation that satisfies the claims and the rules holds an image of
/// each row, under one map of the witnesses that keeps every constant. A
/// row of constants is therefore in the tables exactly when it follows.
///
/// It does not propose that every firing of a pass is listed. The head of
/// one trigger can be satisfied by the rows of another firing of the same
/// pass, and evidence that leaves the first firing out is then a proposal
/// of the same kind. The chase itself lists both. A signed
/// relation with no table has no row. The positions, terms and symbols are
/// those of one prepared theory in one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chase {
    /// The content identity of the atom the chase was asked about, or `None`
    /// for a chase that materializes the rows and is asked nothing. The
    /// tables settle other atoms too, and evidence about another atom names
    /// that atom.
    pub question: Option<Digest>,
    /// Why the chase of these rules ends.
    pub certificate: TerminationCertificate,
    /// The witnesses. Each names only earlier ones.
    pub witnesses: Box<[Witness]>,
    /// The subject, the predicate and the object of each triple term that a
    /// rule built. Each names only earlier ones, no two are equal and no
    /// constant of the theory names one.
    #[cfg(feature = "construction-exercise")]
    pub quoted: Box<[[Value; 3]]>,
    /// The steps that conclude every row, in topological order.
    pub steps: Box<[ChaseStep]>,
    /// The rows of each signed relation.
    pub tables: Box<[ChaseTable]>,
}

/// The first obligation that only the evidence of a chase has and that it
/// fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChaseFault {
    /// The evidence is about another question.
    Question {
        /// The identity of the atom asked about, or `None` when the check
        /// asks nothing.
        expected: Option<Digest>,
        /// The identity the evidence names, or `None` when it names none.
        found: Option<Digest>,
    },
    /// A witness names no existential variable of a rule, has a frontier
    /// that does not fit the rule, or rests on a witness that is not
    /// earlier.
    Witness {
        /// The position of the witness.
        witness: u32,
    },
    /// Two witnesses have one rule, one variable and one frontier.
    Twin {
        /// The position of the later one.
        witness: u32,
    },
    /// No firing creates a witness.
    Orphan {
        /// The position of the witness.
        witness: u32,
    },
    /// A step applies a rule with an existential variable as one without,
    /// or the reverse.
    Kind {
        /// The step.
        step: u32,
    },
    /// A firing does not name the witnesses of its own rule, variables and
    /// frontier, or names one that an earlier firing created.
    Created {
        /// The step.
        step: u32,
    },
    /// A step names no earlier firing or no atom of its head.
    Atom {
        /// The step.
        step: u32,
    },
    /// What a step concludes is no row of the tables.
    Unlisted {
        /// The step.
        step: u32,
    },
    /// A step concludes a row that an earlier step concludes.
    Again {
        /// The step.
        step: u32,
    },
    /// The row that a step concludes states another pass than the one the
    /// step adds it in.
    Pass {
        /// The step.
        step: u32,
    },
    /// Rows of the passes before a firing satisfied its whole head, so the
    /// trigger was not to fire.
    Satisfied {
        /// The step.
        step: u32,
    },
    /// The body of an existential rule holds and no rows satisfy its whole
    /// head by the next pass, so a trigger is still active.
    Active {
        /// The position of the rule.
        rule: u32,
    },
    /// A triple term rests on a value that is not earlier.
    #[cfg(feature = "construction-exercise")]
    Part {
        /// The position of the triple term.
        quoted: u32,
    },
    /// A triple term is equal to an earlier one, or a constant of the theory
    /// names it.
    #[cfg(feature = "construction-exercise")]
    Same {
        /// The position of the triple term.
        quoted: u32,
    },
    /// No firing builds a triple term.
    #[cfg(feature = "construction-exercise")]
    Unbuilt {
        /// The position of the triple term.
        quoted: u32,
    },
    /// A firing builds a triple term that the evidence does not list.
    #[cfg(feature = "construction-exercise")]
    Unnamed {
        /// The step.
        step: u32,
    },
}

/// Visits the variants of [`ChaseFault`], and the variants that a build adds.
macro_rules! chase_faults {
    ($($more:tt)*) => {
        thin_rust_error::error_visit! {
            Question { expected, found } => "chase-question" {
                "expected" => Value(question_value(expected.as_ref())),
                "found" => Value(question_value(found.as_ref())),
            },
            Witness { witness } => "chase-witness" { "witness" => Unsigned(u128::from(*witness)) },
            Twin { witness } => "chase-twin" { "witness" => Unsigned(u128::from(*witness)) },
            Orphan { witness } => "chase-orphan" { "witness" => Unsigned(u128::from(*witness)) },
            Kind { step } => "chase-kind" { "step" => Unsigned(u128::from(*step)) },
            Created { step } => "chase-created" { "step" => Unsigned(u128::from(*step)) },
            Atom { step } => "chase-atom" { "step" => Unsigned(u128::from(*step)) },
            Unlisted { step } => "chase-unlisted" { "step" => Unsigned(u128::from(*step)) },
            Again { step } => "chase-again" { "step" => Unsigned(u128::from(*step)) },
            Pass { step } => "chase-pass" { "step" => Unsigned(u128::from(*step)) },
            Satisfied { step } => "chase-satisfied" { "step" => Unsigned(u128::from(*step)) },
            Active { rule } => "chase-active" { "rule" => Unsigned(u128::from(*rule)) },
            $($more)*
        }
    };
}

impl StructuredError for ChaseFault {
    #[cfg(not(feature = "construction-exercise"))]
    chase_faults! {}

    #[cfg(feature = "construction-exercise")]
    chase_faults! {
        Part { quoted } => "chase-part" { "quoted" => Unsigned(u128::from(*quoted)) },
        Same { quoted } => "chase-same" { "quoted" => Unsigned(u128::from(*quoted)) },
        Unbuilt { quoted } => "chase-unbuilt" { "quoted" => Unsigned(u128::from(*quoted)) },
        Unnamed { step } => "chase-unnamed" { "step" => Unsigned(u128::from(*step)) },
    }
}

fn question_value(question: Option<&Digest>) -> ErrorValue<'_> {
    question.map_or(ErrorValue::Absent, |digest| {
        ErrorValue::Bytes(digest.as_bytes())
    })
}

impl fmt::Display for ChaseFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Question { expected, found } => {
                formatter.write_str("a chase about ")?;
                asked(found.as_ref(), formatter)?;
                formatter.write_str(", not ")?;
                asked(expected.as_ref(), formatter)
            }
            Self::Witness { witness } => {
                write!(formatter, "witness {witness} does not fit its rule")
            }
            Self::Twin { witness } => write!(
                formatter,
                "witness {witness} has the rule, variable and frontier of an earlier one"
            ),
            Self::Orphan { witness } => write!(formatter, "no firing creates witness {witness}"),
            Self::Kind { step } => {
                write!(formatter, "step {step} applies a rule of the other kind")
            }
            Self::Created { step } => {
                write!(formatter, "step {step} does not create its own witnesses")
            }
            Self::Atom { step } => {
                write!(
                    formatter,
                    "step {step} names no head atom of an earlier firing"
                )
            }
            Self::Unlisted { step } => {
                write!(formatter, "what step {step} concludes is no row")
            }
            Self::Again { step } => {
                write!(formatter, "step {step} concludes a row of an earlier step")
            }
            Self::Pass { step } => {
                write!(formatter, "the row of step {step} states another pass")
            }
            Self::Satisfied { step } => {
                write!(
                    formatter,
                    "the head of the firing of step {step} held before it"
                )
            }
            Self::Active { rule } => {
                write!(formatter, "a trigger of rule {rule} is active")
            }
            #[cfg(feature = "construction-exercise")]
            Self::Part { quoted } => {
                write!(formatter, "triple term {quoted} rests on a later value")
            }
            #[cfg(feature = "construction-exercise")]
            Self::Same { quoted } => {
                write!(formatter, "triple term {quoted} is an earlier value")
            }
            #[cfg(feature = "construction-exercise")]
            Self::Unbuilt { quoted } => {
                write!(formatter, "no firing builds triple term {quoted}")
            }
            #[cfg(feature = "construction-exercise")]
            Self::Unnamed { step } => {
                write!(
                    formatter,
                    "step {step} builds a triple term that is not listed"
                )
            }
        }
    }
}

/// Writes the question a chase is about.
fn asked(question: Option<&Digest>, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match question {
        Some(question) => write!(formatter, "question {question}"),
        None => formatter.write_str("no question"),
    }
}

/// The identity of a witness: a digest of the identity of its rule, the
/// ordinal of its variable and the identities of its frontier values in
/// order. The identity of a constant is the digest of its term.
///
/// The key is of a domain of its own, so no witness has the identity of a
/// term. The digest requests no memory, however wide the frontier is.
#[must_use]
pub fn witness_identity(rule: &Digest, variable: u32, frontier: &[Digest]) -> Digest {
    let mut key = KeyWriter::digesting(Domain::Witness, VERSION);
    key.digest(rule).uint(u64::from(variable));
    key.uint(frontier.len() as u64);
    for value in frontier {
        key.digest(value);
    }
    key.sum()
}

/// The identity of a triple term that a rule built: a digest of the
/// identities of its subject, its predicate and its object.
///
/// Equal triple terms have one identity, and a change of any part changes
/// it. The key is of a domain of its own, so no triple term has the identity
/// of a witness or of a term.
#[cfg(feature = "construction-exercise")]
#[must_use]
pub fn quoted_identity(parts: &[Digest; 3]) -> Digest {
    let mut key = KeyWriter::digesting(Domain::Quoted, VERSION);
    for part in parts {
        key.digest(part);
    }
    key.sum()
}

impl Chase {
    /// The size of the chase, as
    /// [`Quantity::ProofBytes`](entailkit_core::Quantity::ProofBytes) counts
    /// it. It is the same on every target.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        proof_size(self.entries() as u64, self.digests())
    }

    /// The digests the chase holds: those of its question, its program and
    /// its source.
    pub(crate) fn digests(&self) -> u64 {
        2 + u64::from(self.question.is_some())
    }

    /// The number of entries a reader of the evidence reads: those of the
    /// certificate, one for each witness, step, table and row, and one for
    /// each value and position these name.
    pub(crate) fn entries(&self) -> usize {
        let witnesses = self.witnesses.iter();
        let witnesses = witnesses.map(|witness| 1 + witness.frontier.len());
        let steps = self.steps.iter().map(|step| match step {
            ChaseStep::Claim(_) | ChaseStep::Head { .. } => 1,
            ChaseStep::Rule {
                substitution,
                premises,
                ..
            } => 1 + substitution.len() + premises.len(),
            ChaseStep::Trigger {
                substitution,
                witnesses,
                premises,
                ..
            } => 1 + substitution.len() + witnesses.len() + premises.len(),
        });
        let rows = |table: &ChaseTable| {
            let rows = table.rows.iter().map(|row| 1 + row.values.len());
            1 + rows.sum::<usize>()
        };
        let tables = self.tables.iter().map(rows);
        let listed = witnesses.chain(steps).chain(tables);
        // A triple term is an entry with its three parts.
        #[cfg(feature = "construction-exercise")]
        let listed = listed.chain([self.quoted.len().saturating_mul(4)]);
        self.certificate.entries() + listed.sum::<usize>()
    }

    /// The identity of what the chase states about `theory`: its question,
    /// its certificate, the set of its witnesses, the set of its steps and
    /// its rows with their passes.
    ///
    /// It is the identity of [`Evidence`](crate::Evidence) that holds the
    /// chase. A chase about no question has the identity of no chase about
    /// one.
    ///
    /// # Errors
    ///
    /// Returns the [`Mismatch`] of the first part that has no identity in
    /// `theory`, as [`Evidence::identity`](crate::Evidence::identity) does.
    pub fn identity(&self, theory: &PreparedTheory) -> Result<Digest, Mismatch> {
        let mut key = KeyWriter::new(Domain::Evidence, VERSION);
        match &self.question {
            Some(question) => key.uint(ASKED).digest(&theory.snapshot()).digest(question),
            None => key.uint(UNASKED).digest(&theory.snapshot()),
        };
        self.certificate.write(theory, &mut key)?;
        let named = self.named(theory)?;
        set(&named.witnesses.iter().copied().collect(), &mut key);
        set(&named.steps(&self.steps)?, &mut key);
        named.tables(&self.tables, &mut key)?;
        #[cfg(feature = "construction-exercise")]
        if !named.quoted.is_empty() {
            set(&named.quoted.iter().copied().collect(), &mut key);
        }
        Ok(key.finish().digest())
    }

    /// The [`witness_identity`] of each witness, in the order of the list.
    ///
    /// # Errors
    ///
    /// Returns [`Mismatch::Chase`] for a witness that names no rule of the
    /// theory or no earlier witness, and [`Mismatch::Foreign`] for a term of
    /// another instance of it.
    pub fn witness_identities(&self, theory: &PreparedTheory) -> Result<Vec<Digest>, Mismatch> {
        Ok(self.named(theory)?.witnesses)
    }

    /// Reads the identity of each witness.
    fn named<'a>(&self, theory: &'a PreparedTheory) -> Result<Named<'a>, Mismatch> {
        let mut named = Named {
            theory,
            witnesses: Vec::with_capacity(self.witnesses.len()),
            #[cfg(feature = "construction-exercise")]
            quoted: Vec::with_capacity(self.quoted.len()),
        };
        // A witness can be made for a triple term and a triple term of a
        // witness, so the two lists are read together.
        #[cfg(feature = "construction-exercise")]
        named.build(&self.quoted)?;
        for (position, witness) in (0_u32..).zip(&self.witnesses) {
            let fault = ChaseFault::Witness { witness: position };
            let rule = at(theory.rules(), witness.rule, fault.into())?;
            let frontier = named.values(&witness.frontier, fault.into())?;
            let identity = witness_identity(&rule.identity, witness.variable, &frontier);
            named.witnesses.push(identity);
            #[cfg(feature = "construction-exercise")]
            named.build(&self.quoted)?;
        }
        #[cfg(feature = "construction-exercise")]
        if named.quoted.len() < self.quoted.len() {
            let quoted = u32::try_from(named.quoted.len()).unwrap_or(u32::MAX);
            return Err(ChaseFault::Part { quoted }.into());
        }
        Ok(named)
    }
}

/// The content of the rows of one signed relation, each with its pass.
type Contents = BTreeSet<(Vec<Digest>, u32)>;

/// The theory with the identity of each witness read so far.
struct Named<'a> {
    theory: &'a PreparedTheory,
    witnesses: Vec<Digest>,
    /// The identity of each triple term read so far.
    #[cfg(feature = "construction-exercise")]
    quoted: Vec<Digest>,
}

impl Named<'_> {
    /// Reads the triple terms that name only values read so far, up to the
    /// first that does not.
    #[cfg(feature = "construction-exercise")]
    fn build(&mut self, listed: &[[Value; 3]]) -> Result<(), Mismatch> {
        while let Some(parts) = listed.get(self.quoted.len()) {
            let read = |list: &[Digest], place: u32| {
                usize::try_from(place).is_ok_and(|place| place < list.len())
            };
            let ready = parts.iter().all(|part| match *part {
                Value::Constant(_) => true,
                Value::Witness(witness) => read(&self.witnesses, witness),
                Value::Quoted(quoted) => read(&self.quoted, quoted),
            });
            if !ready {
                break;
            }
            let parts = self.values(parts, Mismatch::Foreign)?;
            let parts = <[Digest; 3]>::try_from(parts).map_err(|_parts| Mismatch::Length)?;
            self.quoted.push(quoted_identity(&parts));
        }
        Ok(())
    }

    fn values(&self, values: &[Value], fault: Mismatch) -> Result<Vec<Digest>, Mismatch> {
        let identity = |value: &Value| match *value {
            Value::Constant(term) => content(self.theory, term, fault),
            Value::Witness(witness) => at(&self.witnesses, witness, fault).copied(),
            #[cfg(feature = "construction-exercise")]
            Value::Quoted(quoted) => at(&self.quoted, quoted, fault).copied(),
        };
        values.iter().map(identity).collect()
    }

    /// The digest of each step, which covers the digests of the steps it
    /// rests on.
    fn steps(&self, steps: &[ChaseStep]) -> Result<BTreeSet<Digest>, Mismatch> {
        let mut digests: Vec<Digest> = Vec::with_capacity(steps.len());
        for (index, step) in steps.iter().enumerate() {
            let position = u32::try_from(index).map_err(|_overflow| Mismatch::Length)?;
            let mut key = KeyWriter::new(Domain::Evidence, VERSION);
            match step {
                ChaseStep::Claim(claim) => {
                    let missing = Mismatch::Claim { step: position };
                    let found = at(self.theory.claims(), *claim, missing)?;
                    key.uint(CLAIM).digest(&found.identity);
                }
                ChaseStep::Rule {
                    rule,
                    substitution,
                    premises,
                } => {
                    key.uint(RULE);
                    let used = (*rule, &**substitution, &**premises);
                    self.applied(position, used, &digests, &mut key)?;
                }
                ChaseStep::Trigger {
                    rule,
                    substitution,
                    witnesses,
                    premises,
                } => {
                    key.uint(TRIGGER);
                    let used = (*rule, &**substitution, &**premises);
                    self.applied(position, used, &digests, &mut key)?;
                    key.uint(witnesses.len() as u64);
                    for &witness in witnesses {
                        let missing = ChaseFault::Created { step: position };
                        key.digest(at(&self.witnesses, witness, missing.into())?);
                    }
                }
                ChaseStep::Head { trigger, atom } => {
                    let missing = ChaseFault::Atom { step: position };
                    key.uint(HEAD);
                    key.digest(at(&digests, *trigger, missing.into())?);
                    key.uint(u64::from(*atom));
                }
            }
            digests.push(key.finish().digest());
        }
        Ok(digests.into_iter().collect())
    }

    /// Appends the rule of a step, its substitution and its premises.
    fn applied(
        &self,
        step: u32,
        (rule, substitution, premises): (u32, &[Value], &[u32]),
        earlier: &[Digest],
        key: &mut KeyWriter,
    ) -> Result<(), Mismatch> {
        let law = at(self.theory.rules(), rule, Mismatch::Rule { step })?;
        key.digest(&law.identity).uint(substitution.len() as u64);
        for (variable, value) in (0_u32..).zip(substitution) {
            let open = Mismatch::Value { step, variable };
            for digest in self.values(core::slice::from_ref(value), open)? {
                key.digest(&digest);
            }
        }
        key.uint(premises.len() as u64);
        for (port, &premise) in (0_u32..).zip(premises) {
            key.digest(at(earlier, premise, Mismatch::Order { step, port })?);
        }
        Ok(())
    }

    /// Appends the rows of each signed relation that has one, in the order
    /// of their content.
    fn tables(&self, listed: &[ChaseTable], key: &mut KeyWriter) -> Result<(), Mismatch> {
        let mut tables: BTreeMap<(Sign, Digest), Contents> = BTreeMap::new();
        for (table, stated) in (0_u32..).zip(listed) {
            let relation = self.theory.terms().symbol_digest(stated.relation);
            let relation = relation.map_err(|_error| Mismatch::Foreign)?;
            for (row, held) in (0_u32..).zip(&stated.rows) {
                let operand = 0;
                let open = Mismatch::Entry {
                    table,
                    row,
                    operand,
                };
                let values = self.values(&held.values, open)?;
                let rows = tables.entry((stated.sign, relation)).or_default();
                rows.insert((values, held.pass));
            }
        }
        key.uint(tables.len() as u64);
        for ((sign, relation), rows) in &tables {
            key.uint(u64::from(*sign == Sign::Negative));
            key.digest(relation).uint(rows.len() as u64);
            for (values, pass) in rows {
                key.uint(u64::from(*pass)).uint(values.len() as u64);
                for value in values {
                    key.digest(value);
                }
            }
        }
        Ok(())
    }
}
