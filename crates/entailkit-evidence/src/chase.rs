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

use crate::certificate::TerminationCertificate;
use crate::identity::{VERSION, at, content};
use crate::mismatch::Mismatch;

/// The field that opens the key of each kind of step.
const CLAIM: u64 = 7;
const RULE: u64 = 8;
const TRIGGER: u64 = 9;
const HEAD: u64 = 10;
/// The field that opens the key of a position of a certificate.
const RANK: u64 = 11;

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
/// It proposes that the rows are exactly those of the restricted chase
/// under the schedule of its certificate. They then satisfy the claims and
/// every rule. Every interpretation that satisfies both holds an image of
/// each row, under one map of the witnesses that keeps every constant. A
/// row of constants is therefore in the tables exactly when it follows. A signed
/// relation with no table has no row. The positions, terms and symbols are
/// those of one prepared theory in one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chase {
    /// Why the chase of these rules ends.
    pub certificate: TerminationCertificate,
    /// The witnesses. Each names only earlier ones.
    pub witnesses: Box<[Witness]>,
    /// The steps that conclude every row, in topological order.
    pub steps: Box<[ChaseStep]>,
    /// The rows of each signed relation.
    pub tables: Box<[ChaseTable]>,
}

/// The first obligation that only the evidence of a chase has and that it
/// fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChaseFault {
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
}

impl fmt::Display for ChaseFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
        }
    }
}

/// The identity of a witness: a digest of the identity of its rule, the
/// ordinal of its variable and the identities of its frontier values in
/// order. The identity of a constant is the digest of its term.
///
/// The key is of a domain of its own, so no witness has the identity of a
/// term.
#[must_use]
pub fn witness_identity(rule: &Digest, variable: u32, frontier: &[Digest]) -> Digest {
    let mut key = KeyWriter::new(Domain::Witness, VERSION);
    key.digest(rule).uint(u64::from(variable));
    key.uint(frontier.len() as u64);
    for value in frontier {
        key.digest(value);
    }
    key.finish().digest()
}

impl Chase {
    /// The number of entries a reader of the evidence reads: one for each
    /// rank, witness, step, table and row, and one for each value, constant
    /// and position these name.
    pub(crate) fn entries(&self) -> usize {
        let ranks = self.certificate.ranks.iter();
        let ranks = ranks.map(|rank| 1 + rank.position.constants.len());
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
        ranks.chain(witnesses).chain(steps).chain(tables).sum()
    }

    /// Appends the content of the evidence to a key: the certificate, the
    /// set of witnesses, the set of steps and the rows with their passes.
    pub(crate) fn write(
        &self,
        theory: &PreparedTheory,
        key: &mut KeyWriter,
    ) -> Result<(), Mismatch> {
        certificate(theory, &self.certificate, key)?;
        let mut named = Named {
            theory,
            witnesses: Vec::with_capacity(self.witnesses.len()),
        };
        for (position, witness) in (0_u32..).zip(&self.witnesses) {
            let fault = ChaseFault::Witness { witness: position };
            let rule = at(theory.rules(), witness.rule, fault.into())?;
            let frontier = named.values(&witness.frontier, fault.into())?;
            let identity = witness_identity(&rule.identity, witness.variable, &frontier);
            named.witnesses.push(identity);
        }
        set(&named.witnesses.iter().copied().collect(), key);
        set(&named.steps(&self.steps)?, key);
        named.tables(&self.tables, key)
    }
}

/// The content of the rows of one signed relation, each with its pass.
type Contents = BTreeSet<(Vec<Digest>, u32)>;

/// Appends a set of digests in order.
fn set(digests: &BTreeSet<Digest>, key: &mut KeyWriter) {
    key.uint(digests.len() as u64);
    for digest in digests {
        key.digest(digest);
    }
}

/// Appends the content of a certificate, its ranks as a set.
fn certificate(
    theory: &PreparedTheory,
    certificate: &TerminationCertificate,
    key: &mut KeyWriter,
) -> Result<(), Mismatch> {
    key.text(certificate.criterion.id());
    key.uint(u64::from(certificate.law));
    key.digest(&certificate.program);
    key.text(&certificate.schedule);
    set(&certificate.sources.iter().copied().collect(), key);
    let mut ranks = BTreeSet::new();
    for rank in &certificate.ranks {
        let position = &rank.position;
        let relation = theory.terms().symbol_digest(position.relation);
        let mut entry = KeyWriter::new(Domain::Evidence, VERSION);
        entry.uint(RANK);
        entry.uint(u64::from(position.sign == Sign::Negative));
        entry.digest(&relation.map_err(|_error| Mismatch::Foreign)?);
        entry.uint(u64::from(position.slot));
        entry.uint(position.constants.len() as u64);
        for constant in &position.constants {
            entry.uint(u64::from(constant.is_some()));
            if let Some(term) = *constant {
                entry.digest(&content(theory, term, Mismatch::Foreign)?);
            }
        }
        entry.uint(u64::from(rank.rank));
        ranks.insert(entry.finish().digest());
    }
    set(&ranks, key);
    Ok(())
}

/// The theory with the identity of each witness read so far.
struct Named<'a> {
    theory: &'a PreparedTheory,
    witnesses: Vec<Digest>,
}

impl Named<'_> {
    fn values(&self, values: &[Value], fault: Mismatch) -> Result<Vec<Digest>, Mismatch> {
        let identity = |value: &Value| match *value {
            Value::Constant(term) => content(self.theory, term, fault),
            Value::Witness(witness) => at(&self.witnesses, witness, fault).copied(),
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
