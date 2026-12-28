// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The two rules, the selected graph and the inactive audit claim.

use std::collections::BTreeSet;

use entailkit::{
    Cancellation, Engine, Envelopes, EpistemicEnvelope, Force, HostGrant, Investigation, Literal,
    Outcome, PreparedTheory, Query, QueryRef, Request, ResourceEnvelope, ScopeGrant, ScopeId,
    Selection, Sign, SourceRef, TermId, TheoryDraft, ValueEnvelope,
};
use entailkit_kernel::Inputs;

use crate::{CAP, Result};

fn grant(steps: u64) -> ResourceEnvelope {
    ResourceEnvelope {
        source_units: CAP,
        expanded_occurrences: CAP,
        steps,
        ..ResourceEnvelope::UNBOUNDED
    }
}

pub(crate) struct Case {
    engine: Engine,
    pub(crate) theory: PreparedTheory,
    pub(crate) graph: [ScopeId; 1],
    queries: Vec<QueryRef>,
}

impl Case {
    pub(crate) fn new(
        nodes: usize,
        edges: &[(usize, usize)],
        stated: &[(Sign, usize)],
        recursive: bool,
    ) -> Result<Self> {
        let mut draft = TheoryDraft::new();
        let sort = draft.sort("node")?;
        let node = draft.base(sort)?;
        let prop = draft.prop()?;
        let unary = draft.arrow(node, prop)?;
        let binary = draft.arrow(node, unary)?;
        let predicate = draft.symbol("reach", unary)?;
        let reach = draft.constant(predicate)?;
        let relation = draft.symbol("edge", binary)?;
        let edge = draft.constant(relation)?;
        let source = draft.variable("x", node)?;
        let target = draft.variable("y", node)?;
        let x = draft.reference(source)?;
        let y = draft.reference(target)?;
        let from = draft.apply(reach, &[x])?;
        let link = Literal::positive(draft.apply(edge, &[x, y])?);
        let head = Literal::positive(draft.apply(reach, &[y])?);
        draft.rule(&[source, target], &[Literal::negative(from), link], head)?;
        if recursive {
            draft.rule(&[source, target], &[Literal::positive(from), link], head)?;
        }

        let graph = draft.scope("graph")?;
        let audit = draft.scope("audit")?;
        let mut terms = Vec::new();
        let mut goals = Vec::new();
        let mut queries = Vec::new();
        for i in 0..nodes {
            let symbol = draft.symbol(&format!("node{i}"), node)?;
            let term = draft.constant(symbol)?;
            terms.push(term);
            let goal = draft.apply(reach, &[term])?;
            goals.push(goal);
            queries.push(draft.query(goal)?);
        }
        for &(i, j) in edges {
            let atom = draft.apply(edge, &[terms[i], terms[j]])?;
            draft.claim(
                Literal::positive(atom),
                graph,
                Force::Asserted,
                SourceRef::new("graph"),
            )?;
        }
        for &(sign, i) in stated {
            let atom = match sign {
                Sign::Positive => Literal::positive(goals[i]),
                Sign::Negative => Literal::negative(goals[i]),
            };
            draft.claim(atom, graph, Force::Asserted, SourceRef::new("graph"))?;
        }
        draft.claim(
            Literal::positive(goals[0]),
            audit,
            Force::Asserted,
            SourceRef::new("audit"),
        )?;
        let engine = Engine::new(HostGrant {
            resource: grant(CAP),
            scopes: ScopeGrant::Any,
        });
        let theory = engine.prepare(&draft, &Selection::signed_rules())?;
        let graph = [theory.scope("graph").ok_or("missing graph scope")?];
        Ok(Self {
            engine,
            theory,
            graph,
            queries,
        })
    }

    pub(crate) fn query(&self, i: usize) -> Result<Query> {
        Ok(*self.theory.query(self.queries[i])?)
    }

    pub(crate) fn node(&self, i: usize) -> Result<TermId> {
        Ok(self.theory.arguments(self.query(i)?.goal)?[0])
    }

    pub(crate) fn inputs(&self, i: usize) -> Result<Inputs<'_>> {
        Ok(Inputs {
            theory: &self.theory,
            question: self.query(i)?,
            premises: &self.graph,
        })
    }

    /// Charge both admissions and leave room for a typed stop.
    pub(crate) fn ask(&self, i: usize, ceiling: u64) -> Result<(Outcome, u64)> {
        let epistemic = EpistemicEnvelope {
            scopes: BTreeSet::from(["graph".into()]),
        };
        let request = Request {
            question: self.queries[i],
            scope: "graph".into(),
            contract: Selection::signed_rules(),
            envelopes: Envelopes {
                resource: grant(ceiling),
                epistemic: epistemic.clone(),
                value: ValueEnvelope::default(),
            },
        };
        let mut investigation = Investigation::open(&self.engine, &self.theory, request)?;
        let lease = investigation.statement().balance.remaining;
        let branch = investigation
            .begin(&epistemic, lease, &Cancellation::new())
            .map_err(|e| format!("lease refused: {e:?}"))?;
        let outcome = investigation
            .run(branch)
            .map_err(|e| format!("foreign branch: {e:?}"))?;
        let balance = investigation.statement().balance;
        let spent = balance.spent.total();
        assert_eq!(spent + balance.reserved + balance.remaining, ceiling);
        Ok((outcome, spent))
    }
}
