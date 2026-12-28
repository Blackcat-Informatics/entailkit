// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The finite positive theory and a retained native materialization.

use crate::{
    CAP, Result,
    trace::{Edge, Edit, Signs, View},
};
use entailkit::{
    Cancellation, Closure, Engine, Envelopes, EpistemicEnvelope, Force, HostGrant, Literal,
    PreparedTheory, QueryRef, Request, ResourceEnvelope, ScopeGrant, ScopeId, Selection, Sign,
    SourceRef, Step, TermId, TheoryDraft, ValueEnvelope,
};
use entailkit_datalog::{Materialization, saturate};
use entailkit_kernel::check_closure;
use entailkit_session::Ledger;
use std::collections::BTreeSet;
use std::io::Write;
use std::mem::size_of_val;

fn resource(steps: u64) -> ResourceEnvelope {
    ResourceEnvelope {
        steps,
        source_units: CAP,
        expanded_occurrences: CAP,
        ..ResourceEnvelope::UNBOUNDED
    }
}

pub(crate) fn scopes(edit: Edit) -> EpistemicEnvelope {
    let mut scopes = BTreeSet::from(["graph".into()]);
    if edit.seed {
        scopes.insert("seed".into());
    }
    if edit.oppose {
        scopes.insert("deny".into());
    }
    EpistemicEnvelope { scopes }
}

pub(crate) struct Native {
    pub engine: Engine,
    pub theory: PreparedTheory,
    question: QueryRef,
    terms: Vec<TermId>,
}

impl Native {
    pub(crate) fn new(n: usize, edges: &[Edge]) -> Result<Self> {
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
        let graph = draft.scope("graph")?;
        let seed = draft.scope("seed")?;
        let deny = draft.scope("deny")?;
        let mut nodes = Vec::new();
        let mut queries = Vec::new();
        for i in 0..n {
            let symbol = draft.symbol(&format!("v{i}"), node)?;
            let value = draft.constant(symbol)?;
            let atom = draft.apply(reach, &[value])?;
            nodes.push(value);
            queries.push(draft.query(atom)?);
            if i == 0 {
                draft.claim(
                    Literal::positive(atom),
                    seed,
                    Force::Asserted,
                    SourceRef::new("seed"),
                )?;
            }
            if i == n - 1 {
                draft.claim(
                    Literal::negative(atom),
                    deny,
                    Force::Asserted,
                    SourceRef::new("deny"),
                )?;
            }
        }
        for &(a, b) in edges {
            let atom = draft.apply(edge, &[nodes[a], nodes[b]])?;
            draft.claim(
                Literal::positive(atom),
                graph,
                Force::Asserted,
                SourceRef::new("graph"),
            )?;
        }
        let engine = Engine::new(HostGrant {
            resource: resource(CAP),
            scopes: ScopeGrant::Any,
        });
        let theory = engine.prepare(&draft, &Selection::signed_rules())?;
        let mut terms = Vec::new();
        for &q in &queries {
            terms.push(theory.arguments(theory.query(q)?.goal)?[0]);
        }
        Ok(Self {
            engine,
            theory,
            question: queries[n - 1],
            terms,
        })
    }

    pub(crate) fn request(&self, cap: u64) -> Request {
        Request {
            question: self.question,
            scope: "graph".into(),
            contract: Selection::signed_rules(),
            envelopes: Envelopes {
                resource: resource(cap),
                epistemic: EpistemicEnvelope {
                    scopes: BTreeSet::from(["graph".into(), "seed".into(), "deny".into()]),
                },
                value: ValueEnvelope::default(),
            },
        }
    }

    fn selected(&self, edit: Edit) -> Result<Vec<ScopeId>> {
        scopes(edit)
            .scopes
            .iter()
            .map(|name| {
                self.theory
                    .scope(name)
                    .ok_or_else(|| "missing scope".into())
            })
            .collect()
    }

    // The positive closure covers edge and positive reach. The independent
    // negative claim is checked separately by the two public schedules.
    fn compare(
        &self,
        closure: &Closure,
        edges: &[Edge],
        expected: u64,
        edit: Edit,
    ) -> Result<Signs> {
        let mut missing = BTreeSet::new();
        let last = self.terms.len() - 1;
        for &(a, b) in edges {
            missing.insert(("edge", Sign::Positive, vec![self.terms[a], self.terms[b]]));
        }
        for (i, &term) in self.terms.iter().enumerate() {
            if expected & (1 << i) != 0 {
                missing.insert(("reach", Sign::Positive, vec![term]));
            }
        }
        let mut signs = Signs(false, edit.oppose);
        for table in &closure.interpretation.tables {
            let name = self.theory.terms().symbol_name(table.relation)?;
            for row in &table.rows {
                assert!(
                    missing.remove(&(name, table.sign, row.to_vec())),
                    "unexpected or duplicate row"
                );
                if name == "reach" && **row == [self.terms[last]] {
                    signs.0 = true;
                }
            }
        }
        assert!(missing.is_empty(), "missing premises or consequences");
        Ok(signs)
    }
}

fn bytes(closure: &Closure) -> usize {
    let mut size = size_of::<Closure>()
        + size_of_val(&*closure.derivation.steps)
        + size_of_val(&*closure.interpretation.tables);
    for step in &closure.derivation.steps {
        if let Step::Rule {
            substitution,
            premises,
            ..
        } = step
        {
            size += size_of_val(&**substitution) + size_of_val(&**premises);
        }
    }
    for table in &closure.interpretation.tables {
        size += size_of_val(&*table.rows);
        for row in &table.rows {
            size += size_of_val(&**row);
        }
    }
    size
}

pub(crate) struct Stream {
    state: Materialization,
    account: Ledger,
}

impl Stream {
    pub(crate) fn new() -> Self {
        Self {
            state: Materialization::default(),
            account: Ledger::new(CAP, entailkit::Amounts::UNBOUNDED, &Cancellation::new()),
        }
    }

    pub(crate) fn settle(
        &mut self,
        out: &mut impl Write,
        case: &Native,
        edges: &[Edge],
        edit: Edit,
        expected: u64,
        view: &View,
    ) -> Result<Signs> {
        let selected = case.selected(edit)?;
        let root = case.theory.query(case.question)?.relation;
        let before = self.account.spend();
        let closure = saturate(
            &case.theory,
            root,
            &selected,
            &mut self.state,
            &mut self.account,
        )
        .map_err(|e| format!("unsettled closure: {e:?}"))?;
        let checked = check_closure(&case.theory, root, &selected, &closure, &mut self.account)?;
        assert_eq!(checked.snapshot(), case.theory.snapshot());
        assert_eq!(checked.scopes(), selected);
        assert_eq!(checked.relation(), root);
        if edges == [(0, 1), (1, 2)] && edit.name == "seed" {
            // The first propagation round has not reached the final node.
            let mut short = closure.clone();
            let table = short
                .interpretation
                .tables
                .iter_mut()
                .find(|table| table.relation == root)
                .ok_or("missing reach table")?;
            table.rows = table
                .rows
                .iter()
                .filter(|row| ***row != [case.terms[2]])
                .cloned()
                .collect();
            assert_eq!(table.rows.len(), 2);
            let mut control = Ledger::new(CAP, entailkit::Amounts::UNBOUNDED, &Cancellation::new());
            assert!(matches!(
                check_closure(&case.theory, root, &selected, &short, &mut control),
                Err(entailkit_kernel::Refusal::Mismatch(
                    entailkit::Mismatch::Law { .. }
                ))
            ));
            writeln!(
                out,
                "control truncated=refused check={}",
                control.spend().checking
            )?;
        }
        let signed = case.compare(&closure, edges, expected, edit)?;
        let visible = view.apply(signed, edit.block);
        let target = case.terms.len() - 1;
        assert_eq!(
            visible,
            Signs(!edit.block && expected & (1 << target) != 0, edit.oppose)
        );
        let paid = self.account.spend();
        assert!(paid.total() <= CAP);
        writeln!(
            out,
            "closure edit={} rows={expected:#x} reach={} visible={} read={} maintain={} search={} log={} check={} proof_bytes={} cumulative={}",
            edit.name,
            signed.label(),
            visible.label(),
            paid.reading - before.reading,
            paid.maintenance - before.maintenance,
            paid.search - before.search,
            paid.evidence - before.evidence,
            paid.checking - before.checking,
            bytes(&closure),
            paid.total()
        )?;
        Ok(signed)
    }
}
