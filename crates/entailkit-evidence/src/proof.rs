// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Derivations, finite interpretations and the evidence of least height.

use alloc::boxed::Box;

use entailkit_core::Digest;
use entailkit_ir::Sign;
use entailkit_terms::{SymbolId, TermId};

use crate::chase::Chase;

/// One step of a derivation.
///
/// A step states how its conclusion is obtained and not the conclusion
/// itself. A checker reconstructs the conclusion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The content of the claim at this position of the theory, used as a
    /// premise.
    Claim(u32),
    /// The head of a rule under a substitution.
    Rule {
        /// The position of the rule in the theory.
        rule: u32,
        /// One ground term for each variable of the rule, in the order of
        /// its variable list.
        substitution: Box<[TermId]>,
        /// One earlier step for each body literal, in body order. The
        /// position in this list is the port the premise enters by, and
        /// two ports may name one step.
        premises: Box<[u32]>,
    },
}

/// Steps in topological order. The last step concludes the literal the
/// derivation proposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derivation {
    /// The steps. A step names only earlier steps as premises.
    pub steps: Box<[Step]>,
}

/// The ground atoms of one relation that hold with one sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The sign the atoms hold with.
    pub sign: Sign,
    /// The relation.
    pub relation: SymbolId,
    /// The arguments of each atom that holds, in order.
    pub rows: Box<[Box<[TermId]>]>,
}

/// A finite interpretation of some signed relations.
///
/// A signed relation with a table holds exactly for the rows of the table.
/// A signed relation with no table is left open: the interpretation says
/// nothing about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interpretation {
    /// The tables. Two tables of one signed relation hold for the rows of
    /// both.
    pub tables: Box<[Table]>,
}

/// A derivation with evidence that no derivation of its conclusion is
/// lower.
///
/// The height of a step that uses a claim is zero. The height of a step
/// that applies a rule is one more than the greatest height among its
/// premises, and one for a rule with no body. The height of a derivation is
/// that of its last step, and the least height of a literal is the least
/// among all its derivations from the selected premises.
///
/// The levels bound the least heights from below. A literal of level `h`
/// proposes that no derivation of it is lower than `h`, and a literal the
/// question depends on that no level holds proposes that none is lower than
/// the number of levels. The levels are closed when every selected asserted
/// claim is at level zero and every rule whose body holds in the levels up
/// to `h` has its head at level `h + 1` or lower. By induction on the
/// height, closed levels bound every literal. A derivation of height `n`
/// carries `n - 1` levels, or none when `n` is zero, so it is of least
/// height when its levels are closed and neither a claim nor a rule body
/// that holds in them concludes the question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    /// The derivation.
    pub derivation: Derivation,
    /// The identity of the claim or the rule that each step uses, in the
    /// order of the steps. It names the same declaration in every
    /// preparation of the theory, and a position does not.
    pub identities: Box<[Digest]>,
    /// The literals of each level, from level zero on, for the signed
    /// relations the question depends on with the sign of the conclusion.
    pub levels: Box<[Box<[Table]>]>,
}

/// What a piece of evidence proposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// The question follows with the sign of the last conclusion.
    Derivation(Derivation),
    /// The question follows with the sign of the last conclusion, and no
    /// derivation of it with that sign is lower.
    Explanation(Explanation),
    /// The question does not follow with each sign whose table lacks it.
    Interpretation(Interpretation),
    /// The question follows with each sign whose table holds it and with no
    /// other sign, by the completed chase of the whole theory.
    Chase(Box<Chase>),
}

/// A proposal about one question of one theory.
///
/// The terms, symbols and positions it holds are those of one prepared
/// theory in one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    /// The snapshot identity of the theory the evidence is about.
    pub snapshot: Digest,
    /// What the evidence proposes.
    pub body: Body,
}

/// A proposal that the relations of an interpretation hold for exactly the
/// rows that follow from one theory.
///
/// The interpretation proposes that nothing else follows, and the
/// derivation proposes that every row does. One derivation holds the steps
/// of every row, so a step that several rows rest on is stated once. The
/// terms, symbols and positions are those of one prepared theory in one
/// process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closure {
    /// The snapshot identity of the theory the closure is of.
    pub snapshot: Digest,
    /// The rows of each relation.
    pub interpretation: Interpretation,
    /// Steps that conclude every row. It has no step when no table has a
    /// row.
    pub derivation: Derivation,
}

/// The bytes of evidence that holds some entries and some digests.
#[must_use]
pub const fn proof_size(entries: u64, digests: u64) -> u64 {
    let entries = entries.saturating_mul(8);
    entries.saturating_add(digests.saturating_mul(32))
}

/// The entries of a derivation: one for each step and one for each value and
/// each premise that a step names.
fn stepped(derivation: &Derivation) -> usize {
    let named = |step: &Step| match step {
        Step::Claim(_) => 1,
        Step::Rule {
            substitution,
            premises,
            ..
        } => 1 + substitution.len() + premises.len(),
    };
    derivation.steps.iter().map(named).sum()
}

/// The entries of some tables: one for each table, each row and each term.
fn tabled(tables: &[Table]) -> usize {
    let held = |table: &Table| {
        let rows = table.rows.iter().map(|row| 1 + row.len());
        1 + rows.sum::<usize>()
    };
    tables.iter().map(held).sum()
}

impl Closure {
    /// The size of the closure, as
    /// [`Quantity::ProofBytes`](entailkit_core::Quantity::ProofBytes) counts
    /// it. It is the same on every target.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let entries = tabled(&self.interpretation.tables) + stepped(&self.derivation);
        proof_size(entries as u64, 1)
    }
}

impl Evidence {
    /// The size of the evidence, as
    /// [`Quantity::ProofBytes`](entailkit_core::Quantity::ProofBytes) counts
    /// it. It is the same on every target.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let digests = match &self.body {
            Body::Derivation(_) | Body::Interpretation(_) => 0,
            Body::Explanation(explanation) => explanation.identities.len() as u64,
            Body::Chase(chase) => chase.digests(),
        };
        proof_size(self.entries(), digests.saturating_add(1))
    }

    /// The entries a reader of the evidence reads: one for each step and
    /// for each term and premise a step names, or one for each table, for
    /// each row and for each term of a row. An explanation has the entries
    /// of its derivation, one for each identity, one for each level and
    /// those of the tables of its levels. A chase has one for each rank,
    /// witness, step, table and row, and one for each value they name.
    #[must_use]
    pub fn entries(&self) -> u64 {
        let entries = match &self.body {
            Body::Derivation(derivation) => stepped(derivation),
            Body::Explanation(explanation) => {
                let levels = explanation.levels.iter().map(|level| 1 + tabled(level));
                let named = stepped(&explanation.derivation) + explanation.identities.len();
                named + levels.sum::<usize>()
            }
            Body::Interpretation(interpretation) => tabled(&interpretation.tables),
            Body::Chase(chase) => chase.entries(),
        };
        entries as u64
    }
}
