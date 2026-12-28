// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Require a checked signed decision and a checked positive fixpoint.

use crate::{
    CAP, Result,
    native::{Native, State},
    source::{Admission, Index, Policy, Refusal},
};
use entailkit::{
    Cancellation, Cause, Continuation, Denial, Digest, EpistemicEnvelope, Evaluation, Evidence,
    Information, Investigation, Mismatch, RequestError, ScopeId, Side, Spend, Unverified,
};
use entailkit_datalog::{Materialization, saturate};
use entailkit_kernel::check_closure;
use entailkit_session::Ledger;

pub(crate) struct Session<'a> {
    native: &'a Native,
    grant: Admission,
    pub index: Index,
    public: Investigation<'a>,
    held: Option<Continuation>,
    positive: Materialization,
    ledger: Ledger,
}

#[derive(Debug)]
pub(crate) struct Point {
    pub state: State,
    pub answer: Information,
    pub snapshot: Digest,
    pub public: Spend,
    pub closure: Spend,
    pub entries: u64,
}

impl<'a> Session<'a> {
    pub(crate) fn new(native: &'a Native, grant: Admission) -> Result<Self> {
        Ok(Self {
            native,
            grant,
            index: Index::new(grant),
            public: native.open()?,
            held: None,
            positive: Materialization::default(),
            ledger: Ledger::new(CAP, entailkit::Amounts::UNBOUNDED, &Cancellation::new()),
        })
    }

    pub(crate) fn continuation(&mut self) -> Result<Continuation> {
        self.held
            .take()
            .ok_or_else(|| "missing continuation".into())
    }

    fn checked_table(&mut self, selected: &EpistemicEnvelope, state: State) -> Result<Information> {
        let theory = &self.native.theory;
        let scopes = selected
            .scopes
            .iter()
            .map(|name| theory.scope(name).ok_or("unauthorized claim"))
            .collect::<std::result::Result<Vec<ScopeId>, _>>()?;
        let relation = theory.query(self.native.question)?.relation;
        let closure = saturate(
            theory,
            relation,
            &scopes,
            &mut self.positive,
            &mut self.ledger,
        )
        .map_err(|halt| format!("incomplete positive closure {halt:?}"))?;
        let checked = check_closure(theory, relation, &scopes, &closure, &mut self.ledger)?;
        assert_eq!(checked.scopes(), scopes);
        assert_eq!(checked.snapshot(), theory.snapshot());
        assert_eq!(checked.relation(), relation);
        assert!(self.ledger.spend().total() <= CAP);
        self.native.compare(&closure, self.grant.graph, state)
    }

    fn settle(&mut self, state: State) -> Result<(Point, Option<Evidence>)> {
        let selected = self.index.selected();
        let expected = self.checked_table(&selected, state)?;
        let available = self.public.statement().balance.remaining;
        let cancel = Cancellation::new();
        let branch = match self.held.take() {
            None => self.public.begin(&selected, available, &cancel),
            Some(old) => self.public.extend(old, &selected, available, &cancel),
        }?;
        let outcome = self
            .public
            .run(branch)
            .map_err(|b| format!("foreign lease {}", b.lease()))?;
        let report = outcome.report;
        assert_eq!(report.evaluation, Evaluation::Completed);
        assert_eq!(report.information, expected);
        assert_ne!(outcome.obligations.support, Side::Open);
        assert_ne!(outcome.obligations.opposition, Side::Open);
        let entries = [&report.proof, &report.counterproof, &report.countermodel]
            .into_iter()
            .flatten()
            .map(Evidence::entries)
            .sum();
        assert!(entries > 0);
        self.held = Some(report.continuation.ok_or("missing completed state")?);
        let balance = self.public.statement().balance;
        assert_eq!(
            balance.spent.total() + balance.reserved + balance.remaining,
            CAP
        );
        let point = Point {
            state,
            answer: expected,
            snapshot: self.native.theory.snapshot(),
            public: balance.spent,
            closure: self.ledger.spend(),
            entries,
        };
        Ok((point, report.proof))
    }

    pub(crate) fn insertions(&mut self) -> Result<([Point; 4], Evidence)> {
        let graph = self.grant.graph;
        self.index.add(0..graph.seed());
        let (left, _) = self.settle(State::Left)?;
        self.index.add(graph.seed()..=graph.seed());
        let (seed, _) = self.settle(State::Seed)?;
        self.index.add(graph.seed() + 1..graph.opposition());
        let (right, _) = self.settle(State::Right)?;
        self.index.add(graph.opposition()..=graph.opposition());
        let (both, proof) = self.settle(State::Opposition)?;
        Ok((
            [left, seed, right, both],
            proof.ok_or("no proof to challenge")?,
        ))
    }

    pub(crate) fn correction(&mut self, proof: &Evidence) -> Result<Point> {
        let before = self.index.selected();
        let removed = self.index.remove(self.grant.graph.seed());
        let selected = self.index.selected();
        let replay = self.public.verify(
            proof,
            &selected,
            self.public.statement().balance.remaining,
            &Cancellation::new(),
        );
        let state = match self.grant.policy {
            Policy::Mutable => {
                assert_eq!(removed, Ok(()));
                assert!(matches!(
                    replay,
                    Err(Unverified::Mismatch(Mismatch::Scope { .. }))
                ));
                State::Deleted
            }
            Policy::Declared => {
                assert_eq!(removed, Err(Refusal::AppendOnly));
                assert_eq!(selected, before);
                assert_eq!(replay?.snapshot(), proof.snapshot);
                State::Refused
            }
        };
        Ok(self.settle(state)?.0)
    }

    fn reject_reuse(&self, old: Continuation, proof: &Evidence) -> Result<()> {
        let selection = self.index.selected();
        let cancel = Cancellation::new();
        let budget = || self.public.statement().balance.remaining;
        let Err(stale) = self.public.extend(old, &selection, budget(), &cancel) else {
            return Err("admitted a stale continuation".into());
        };
        let Denial::Rejected(error) = stale.denial else {
            return Err("stopped before validating the old snapshot".into());
        };
        assert!(error.diagnostics().iter().any(|d| matches!(
            d.cause(),
            Cause::Request(RequestError::StaleSnapshot { .. })
        )));
        assert!(matches!(
            self.public.verify(proof, &selection, budget(), &cancel),
            Err(Unverified::Mismatch(Mismatch::Snapshot { .. }))
        ));
        let mut forbidden = selection;
        forbidden.scopes.insert("seed".into());
        let Err(outside) = self.public.begin(&forbidden, budget(), &cancel) else {
            return Err("admitted a revoked scope".into());
        };
        let Denial::Rejected(reason) = outside.denial else {
            return Err("stopped before checking scope".into());
        };
        assert!(reason.diagnostics().iter().any(|d| matches!(
            d.cause(),
            Cause::Request(RequestError::OutsideInvestigation { .. })
        )));
        Ok(())
    }

    pub(crate) fn restricted(&mut self, old: Continuation, proof: &Evidence) -> Result<[Point; 2]> {
        assert_ne!(self.native.theory.snapshot(), proof.snapshot);
        let g = self.grant.graph;
        self.index
            .add((0..=g.opposition()).filter(|&i| i != g.seed()));
        self.reject_reuse(old, proof)?;
        let (revoked, _) = self.settle(State::Revoked)?;
        assert_eq!(self.index.remove(g.opposition()), Ok(()));
        let (retract, _) = self.settle(State::Retract)?;
        Ok([revoked, retract])
    }
}
