// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Conjunctive heads in answers, and the refusal of existential rules.

use alloc::vec;
use alloc::vec::Vec;

use entailkit_kernel::{Refusal, check_closure};
use entailkit_session::Ledger;

use super::{GRANTED, World, asked, derivation, interpretation, investigate, refused};
use crate::{
    Cancellation, Closure, Completeness, Derivation, Evaluation, Information, Interpretation,
    Literal, Mismatch, Premise, Preservation, QueryRef, Sign, Step, Table, Unsupported, Unverified,
};

use super::engine;

/// `a` is below `b`, and `lt(x, y)` concludes `gt(y, x)` and `same(x)`,
/// stated as one conjunction or as two rules. The questions are `gt(b, a)`,
/// `same(a)` and `same(b)`.
fn mirrored(together: bool) -> (World, [QueryRef; 3]) {
    let mut world = World::new();
    let (a, b) = (world.order.individual("a"), world.order.individual("b"));
    let stated = world.order.less(a, b);
    world.order.assert(stated);
    let (x, x_term) = world.order.variable("x");
    let (y, y_term) = world.order.variable("y");
    let body = Literal::positive(world.order.less(x_term, y_term));
    let above = Literal::positive(world.atom(world.gt, &[y_term, x_term]));
    let same = Literal::positive(world.atom(world.same, &[x_term]));
    if together {
        let body = [Premise::Literal(body)];
        let head: &[Literal] = &[above, same];
        let draft = &mut world.order.draft;
        draft.clause(&[x, y], &[], &body, &[head]).unwrap();
    } else {
        world.rule(&[x, y], &[body], above);
        world.rule(&[x, y], &[body], same);
    }
    let atoms = [
        world.atom(world.gt, &[b, a]),
        world.atom(world.same, &[a]),
        world.atom(world.same, &[b]),
    ];
    let queries = atoms.map(|atom| world.query(atom));
    (world, queries)
}

/// INVARIANT: a conjunctive head answers every question as the rules of its
/// atoms do, with evidence of the same identity.
#[test]
fn a_conjunctive_head_answers_as_the_hand_split_theory() {
    let answers = |together| {
        let (world, queries) = mirrored(together);
        let theory = world.prepare();
        queries.map(|query| {
            let report = investigate(&theory, &asked(query, &["survey"], GRANTED.steps));
            (report.information, report.identities)
        })
    };
    let together = answers(true);
    assert_eq!(together, answers(false));
    let found = together.map(|(information, _)| information);
    let neither = Information::Undetermined;
    assert_eq!(found[0], found[1]);
    assert_ne!(found[0], neither);
    assert_ne!(found[2], found[1]);
}

/// INVARIANT: no evaluator or checker covers an existential rule. The
/// attempt and the explanation report it, and the checker accepts neither a
/// derivation nor an interpretation about its theory, so no countermodel
/// that violates the rule passes.
#[test]
fn an_existential_rule_is_unsupported_and_no_evidence_is_accepted() {
    let (mut world, [query, ..]) = mirrored(false);
    let (x, x_term) = world.order.variable("x");
    let (n, n_term) = world.order.variable("n");
    let body = [Premise::Literal(Literal::positive(
        world.atom(world.same, &[x_term]),
    ))];
    let head: &[Literal] = &[Literal::positive(world.order.less(x_term, n_term))];
    let draft = &mut world.order.draft;
    draft.clause(&[x], &[n], &body, &[head]).unwrap();
    let theory = world.prepare();
    let request = asked(query, &["survey"], GRANTED.steps);
    let part = Unsupported::Existential { rule: 2 };

    let explained = engine().explain(&theory, &request, None, &Cancellation::new());
    for report in [investigate(&theory, &request), explained] {
        assert_eq!(report.evaluation, Evaluation::Unsupported(part));
        assert_eq!(report.information, Information::NotEvaluated);
        assert_eq!(report.completeness, Completeness::Unknown);
        assert_eq!(report.preservation, Preservation::Inapplicable);
        let evidence = (report.proof, report.counterproof, report.countermodel);
        assert_eq!(evidence, (None, None, None));
    }

    let mismatch = Mismatch::Unsupported(part);
    let cited = derivation(&theory, vec![Step::Claim(0)]);
    assert_eq!(refused(&theory, &request, &cited), mismatch);
    // `lt` holds its claim and no row for the witness of `same(a)`.
    let relation = theory.claims()[0].content.relation;
    let row: Vec<_> = theory
        .arguments(theory.claims()[0].content.term)
        .unwrap()
        .to_vec();
    let tables = vec![Table {
        sign: Sign::Positive,
        relation,
        rows: [row.into()].into(),
    }];
    let model = interpretation(&theory, tables.clone());
    assert!(matches!(
        engine().verify(&theory, &request, &model),
        Err(Unverified::Mismatch(found)) if found == mismatch
    ));
    let closure = Closure {
        snapshot: theory.snapshot(),
        interpretation: Interpretation {
            tables: tables.into(),
        },
        derivation: Derivation {
            steps: [Step::Claim(0)].into(),
        },
    };
    let scopes = [theory.scope("survey").unwrap()];
    let mut ledger = Ledger::new(GRANTED.steps, &Cancellation::new());
    let checked = check_closure(&theory, relation, &scopes, &closure, &mut ledger);
    assert_eq!(checked, Err(Refusal::Mismatch(mismatch)));
}
