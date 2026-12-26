// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Derivations and finite interpretations.

use alloc::boxed::Box;

use entailkit_core::Digest;
use entailkit_ir::Sign;
use entailkit_terms::{SymbolId, TermId};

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

/// What a piece of evidence proposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// The question follows with the sign of the last conclusion.
    Derivation(Derivation),
    /// The question does not follow with each sign whose table lacks it.
    Interpretation(Interpretation),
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

impl Evidence {
    /// The entries a reader of the evidence reads: one for each step and
    /// for each term and premise a step names, or one for each table, for
    /// each row and for each term of a row.
    #[must_use]
    pub fn entries(&self) -> u64 {
        let entries: usize = match &self.body {
            Body::Derivation(derivation) => {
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
            Body::Interpretation(interpretation) => {
                let held = |table: &Table| {
                    let rows = table.rows.iter().map(|row| 1 + row.len());
                    1 + rows.sum::<usize>()
                };
                interpretation.tables.iter().map(held).sum()
            }
        };
        entries as u64
    }
}
