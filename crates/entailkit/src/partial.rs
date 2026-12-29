// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The facts of a stopped chase or graph materialization.

use entailkit_chase::{Firing, State};
use entailkit_core::{Digest, Domain, KeyWriter};
use entailkit_datalog::FactRecord;
use entailkit_evidence::{Evaluation, Witness, Work};

use crate::held::Held;
use crate::report::Report;

/// The coverage of one stratum. A chase runs the whole theory as one
/// stratum. A graph materialization asks for one positive relation.
///
/// The admitted rules read signed facts positively. A negative sign
/// requires explicit opposition. No rule infers from a missing row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StratumStatus {
    /// The kernel accepted the full result and the operation delivered it.
    Complete,
    /// The record gives a sound lower bound from whole steps. Absence
    /// establishes nothing. The record carries no closure certificate.
    LowerBound,
    /// No facts are exposed. This includes a stop before the first row
    /// and is required for any stratum that negates an incomplete one.
    Withheld,
}

/// The committed facts of a stopped operation, borrowed from its
/// continuation. This view copies no row and starts no search or check.
///
/// Follow [`FactRecord::rows`] in order to inspect support. Stated facts
/// match asserted claims of the selected scopes. Rule premises are earlier
/// fact numbers. A [`crate::FactOrigin::Given`] names a [`Self::firing`].
/// Its substitution and head use the same dictionary as every other rule.
/// Each [`Witness`] has the identity at its position in the record. With the
/// `construction-exercise` feature the identities of the record also include
/// those of the triple terms that rules built. The position of a witness is
/// then its place among the identities that the record does not list as
/// triple terms.
///
/// A stop can precede checking or interrupt delivery after checking.
/// The supports alone establish no closure and decide no question.
/// A resumed operation checks the whole result before it reports a model.
#[derive(Debug, Clone, Copy)]
pub struct PartialFacts<'a> {
    /// Identity in the partial domain. It binds the question and selected
    /// scopes or the regime, the available snapshot and program, the
    /// consumption and the length of the deterministic record.
    pub identity: Digest,
    /// The snapshot, absent until the run admits or recognizes the graph.
    pub snapshot: Option<Digest>,
    /// The program, absent until the run admits or recognizes the graph.
    pub program: Option<Digest>,
    /// The steps consumed through the stop, including earlier runs.
    pub work: Work,
    /// The candidate rows compared through the stop.
    pub joins: u64,
    /// The coverage of the single result stratum.
    pub status: StratumStatus,
    /// The rows, supports and dictionary at the last whole step.
    pub record: FactRecord<'a>,
    /// The witnesses in order of creation.
    pub witnesses: &'a [Witness],
    chase: Option<&'a State>,
}

impl<'a> PartialFacts<'a> {
    pub(crate) fn stopped(
        held: Option<&'a Held>,
        snapshot: Option<Digest>,
        program: Option<Digest>,
        subject: Digest,
        work: Work,
        joins: u64,
    ) -> Self {
        let mut key = KeyWriter::digesting(Domain::Partial, 1);
        let (record, chase) = match held {
            Some(Held::Chase { selection, chased }) => {
                key.uint(1).digest(selection);
                let state = chased.as_ref().map(|held| &held.state);
                (state.map_or_default(State::record), state)
            }
            Some(Held::Facts(facts)) => {
                key.uint(2);
                (facts.record_of_facts(), None)
            }
            None => {
                key.uint(0);
                (FactRecord::default(), None)
            }
        };
        if let (Some(snapshot), Some(program)) = (snapshot, program) {
            key.digest(&snapshot).digest(&program);
        }
        key.digest(&subject)
            .uint(work.steps)
            .uint(joins)
            .uint(record.positions() as u64);
        let status = if record.positions() == 0 {
            StratumStatus::Withheld
        } else {
            StratumStatus::LowerBound
        };
        Self {
            identity: key.sum(),
            snapshot,
            program,
            work,
            joins,
            status,
            record,
            witnesses: chase.map_or(&[], State::witnesses),
            chase,
        }
    }

    /// The firing and head atom supporting a given row, or `None` for a
    /// number outside the recorded firings.
    #[must_use]
    pub fn firing(&self, number: usize) -> Option<(&'a Firing, u32)> {
        self.chase?.firing(number)
    }
}

impl Report {
    /// The single stratum of a chase. A completed chase has a checked
    /// closure. A stopped one exposes only [`Report::partial`]. Other
    /// reports have no chase stratum.
    #[must_use]
    pub fn chase_status(&self) -> Option<StratumStatus> {
        if self.closure.is_some() {
            return Some(StratumStatus::Complete);
        }
        self.partial().map(|partial| partial.status)
    }

    /// The supported rows of a stopped chase, including those that rest on
    /// witnesses. A completed chase, a refusal and a question answered
    /// without a chase give no partial record.
    #[must_use]
    pub fn partial(&self) -> Option<PartialFacts<'_>> {
        let held = self.continuation.as_ref()?;
        if !matches!(self.evaluation, Evaluation::Stopped(_))
            || !matches!(held.state, Held::Chase { .. })
        {
            return None;
        }
        Some(PartialFacts::stopped(
            Some(&held.state),
            Some(held.snapshot),
            Some(held.program),
            held.question,
            held.work,
            held.joins,
        ))
    }
}
