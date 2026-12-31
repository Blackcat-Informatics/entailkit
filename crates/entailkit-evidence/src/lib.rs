// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Evidence, failed obligations and the vocabulary of results.
//!
//! [`Evidence`] is a proposal. A [`Derivation`] proposes that a literal
//! follows, an [`Explanation`] also proposes that no derivation of the
//! literal is lower, and an [`Interpretation`] proposes that a literal does
//! not follow. Every
//! field is public and nothing here checks one: a checker reconstructs the
//! judgment from the admitted inputs and names the first obligation that
//! fails as a [`Mismatch`].
//! A [`Closure`] proposes both about every row of its relations at once.
//! A [`TerminationCertificate`] proposes that a chase of the rules of a
//! theory ends under one [`SCHEDULE`], whatever the claims, and a [`Chase`]
//! proposes the rows of a model that such a chase reaches, with the steps
//! that conclude them.
//! A [`Strategy`] proposes the truth value of a closed sentence in a finite
//! structure and is about no theory.
//! [`Evidence::identity`] identifies what a piece of evidence states by the
//! content of the theory, with no handle and no position.
//!
//! An operation reserves its steps on a [`Meter`] before it takes them and
//! stops with a [`Stop`]. It names the [`Charge`] its reservations pay for,
//! and a [`Spend`] holds the steps by charge. [`Information`], [`Evaluation`], [`Completeness`]
//! and [`Preservation`] are the values of four independent fields of a
//! result.

#![no_std]

extern crate alloc;

mod certificate;
mod chase;
mod finite;
mod identity;
mod memory;
mod mismatch;
mod proof;
mod result;
mod work;

pub use certificate::{
    Argument, Block, BlockStep, Criterion, HeadPlace, Placeholder, Position, Rank, Reach, Refusals,
    SCHEDULE, Summarized, SummaryTable, SummaryValue, Support, TerminationCertificate, Trace,
    Uncertain, source_identity,
};
pub use chase::{
    Chase, ChaseFault, ChaseRow, ChaseStep, ChaseTable, Value, Witness, quoted_identity,
    witness_identity,
};
pub use finite::{SATISFACTION, Strategy, StrategyFault};
pub use memory::source_size;
pub use mismatch::Mismatch;
pub use proof::{
    Body, Closure, Derivation, Evidence, Explanation, Interpretation, Step, Table, proof_size,
};
pub use result::{Completeness, Evaluation, Information, Preservation, Unsupported};
pub use work::{Aside, Charge, Meter, Spend, Stop, Work};
