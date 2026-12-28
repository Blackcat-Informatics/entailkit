// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! One signed reachability question, admitted again after access changes.

use crate::{
    CAP, Result,
    source::{Admission, Atom, Graph},
};
use entailkit::{
    Closure, Engine, Envelopes, EpistemicEnvelope, Force, HostGrant, Information, Investigation,
    Literal, PreparedTheory, QueryRef, Request, ResourceEnvelope, ScopeGrant, Selection, Sign,
    SourceRef, TermId, TheoryDraft, ValueEnvelope,
};
use std::collections::BTreeSet;

pub(crate) struct Native {
    engine: Engine,
    allowed: EpistemicEnvelope,
    pub theory: PreparedTheory,
    pub question: QueryRef,
    terms: Vec<TermId>,
}

const RESOURCE: ResourceEnvelope = ResourceEnvelope {
    steps: CAP,
    source_units: CAP,
    expanded_occurrences: CAP,
    ..ResourceEnvelope::UNBOUNDED
};

impl Native {
    pub(crate) fn prepare(input: Admission) -> Result<Self> {
        let mut draft = TheoryDraft::new();
        let sort = draft.sort("node")?;
        let node = draft.base(sort)?;
        let prop = draft.prop()?;
        let unary = draft.arrow(node, prop)?;
        let binary = draft.arrow(node, unary)?;
        let predicate = draft.symbol("reach", unary)?;
        let reach = draft.constant(predicate)?;
        let link = draft.symbol("edge", binary)?;
        let edge = draft.constant(link)?;
        let source = draft.variable("x", node)?;
        let target = draft.variable("y", node)?;
        let x = draft.reference(source)?;
        let y = draft.reference(target)?;
        let start = Literal::positive(draft.apply(reach, &[x])?);
        let arc = Literal::positive(draft.apply(edge, &[x, y])?);
        let end = Literal::positive(draft.apply(reach, &[y])?);
        draft.rule(&[source, target], &[start, arc], end)?;
        draft.scope("base")?;
        let mut scopes = BTreeSet::from(["base".into()]);
        let mut nodes = Vec::new();
        let mut queries = Vec::new();
        for i in 0..input.graph.n {
            let symbol = draft.symbol(&format!("v{i}"), node)?;
            let value = draft.constant(symbol)?;
            let atom = draft.apply(reach, &[value])?;
            nodes.push(value);
            queries.push(draft.query(atom)?);
        }
        let last = input.graph.n - 1;
        for (_, row) in input.manifest() {
            let id = draft.scope(&row.scope)?;
            assert!(scopes.insert(row.scope.into_boxed_str()));
            let claim = match row.atom {
                Atom::Edge(a, b) => Literal::positive(draft.apply(edge, &[nodes[a], nodes[b]])?),
                Atom::Support => Literal::positive(draft.apply(reach, &[nodes[0]])?),
                Atom::Opposition => Literal::negative(draft.apply(reach, &[nodes[last]])?),
            };
            draft.claim(claim, id, Force::Asserted, SourceRef::new(row.origin))?;
        }
        let engine = Engine::new(HostGrant {
            resource: RESOURCE,
            scopes: ScopeGrant::Any,
        });
        let theory = engine.prepare(&draft, &Selection::signed_rules())?;
        let mut terms = Vec::new();
        for &query in &queries {
            terms.push(theory.arguments(theory.query(query)?.goal)?[0]);
        }
        Ok(Self {
            engine,
            theory,
            terms,
            question: queries[last],
            allowed: EpistemicEnvelope { scopes },
        })
    }

    pub(crate) fn open(&self) -> Result<Investigation<'_>> {
        let request = Request {
            question: self.question,
            scope: "base".into(),
            contract: Selection::signed_rules(),
            envelopes: Envelopes {
                resource: RESOURCE,
                epistemic: self.allowed.clone(),
                value: ValueEnvelope::default(),
            },
        };
        Ok(Investigation::open(&self.engine, &self.theory, request)?)
    }

    // Reconstruct the expected graph from the trace independently of
    // both indexes, their event keys and the evaluator's state.
    pub(crate) fn compare(
        &self,
        closure: &Closure,
        graph: Graph,
        state: State,
    ) -> Result<Information> {
        let n = graph.n;
        let count = n - usize::from(!graph.cycle);
        let active = if matches!(state, State::Left | State::Seed) {
            count / 2
        } else {
            count
        };
        let mut adjacency = vec![Vec::new(); n];
        let mut rows = BTreeSet::new();
        for (a, links) in adjacency.iter_mut().take(active).enumerate() {
            let b = if a + 1 == n { 0 } else { a + 1 };
            links.push(b);
            rows.insert(("edge", vec![self.terms[a], self.terms[b]]));
        }
        let mut visited = vec![false; n];
        let mut stack = Vec::new();
        if matches!(
            state,
            State::Seed | State::Right | State::Opposition | State::Refused
        ) {
            stack.push(0);
        }
        while let Some(a) = stack.pop() {
            if !visited[a] {
                visited[a] = true;
                stack.extend(&adjacency[a]);
                rows.insert(("reach", vec![self.terms[a]]));
            }
        }
        for table in &closure.interpretation.tables {
            let name = self.theory.terms().symbol_name(table.relation)?;
            assert_eq!(table.sign, Sign::Positive);
            for row in &table.rows {
                assert!(rows.remove(&(name, row.to_vec())), "extra or repeated row");
            }
        }
        assert!(rows.is_empty(), "missing rows");
        let deny = matches!(
            state,
            State::Opposition | State::Deleted | State::Refused | State::Revoked
        );
        Ok(match (visited[n - 1], deny) {
            (false, false) => Information::Neither,
            (true, false) => Information::Supported,
            (true, true) => Information::Both,
            (false, true) => Information::Opposed,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum State {
    Left,
    Seed,
    Right,
    Opposition,
    Deleted,
    Refused,
    Revoked,
    Retract,
}
