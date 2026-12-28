// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Damaged certificates, a model with extra rows and a partial inventory.

use entailkit::{
    Body, Closure, Evaluation, Evidence, Finding, Information, Mismatch, Side, Sign, Stop, Table,
};
use entailkit_kernel::{Refusal, check, check_closure};

use crate::{CAP, Case, Result, exact, ledger, propose};

fn reach(closure: &mut Closure, sign: Sign) -> Result<&mut Table> {
    closure
        .interpretation
        .tables
        .iter_mut()
        .find(|t| t.sign == sign && t.rows.first().is_some_and(|r| r.len() == 1))
        .ok_or_else(|| "missing unary table".into())
}

fn model(closure: &Closure) -> Evidence {
    Evidence {
        snapshot: closure.snapshot,
        body: Body::Interpretation(closure.interpretation.clone()),
    }
}

pub(crate) fn damaged() -> Result<()> {
    let make = |recursive| Case::new(3, &[(0, 1), (1, 2)], &[(Sign::Negative, 0)], recursive);
    let case = make(true)?;
    let inputs = case.inputs(0)?;
    let root = inputs.question.relation;
    let refused = |closure: &Closure| {
        check_closure(&case.theory, root, &case.graph, closure, &mut ledger(CAP))
    };
    let good = propose(&case, &mut ledger(CAP))?;
    exact(&case, &good, &mut ledger(CAP))?;

    // A purported closure after just the first rule. The missing row
    // follows only by the second rule, absent from the truncated theory.
    let short = make(false)?;
    let partial = propose(&short, &mut ledger(CAP))?;
    exact(&short, &partial, &mut ledger(CAP))?;
    assert!(matches!(
        refused(&partial),
        Err(Refusal::Mismatch(Mismatch::Snapshot { .. }))
    ));

    let mut omitted = good.clone();
    reach(&mut omitted, Sign::Positive)?.rows = Box::new([Box::new([case.node(1)?])]);
    assert_eq!(
        check(&inputs, &model(&omitted), &mut ledger(CAP)),
        Err(Refusal::Mismatch(Mismatch::Law { rule: 1 }))
    );
    assert_eq!(
        refused(&omitted),
        Err(Refusal::Mismatch(Mismatch::Law { rule: 1 }))
    );

    let mut missing = good.clone();
    reach(&mut missing, Sign::Negative)?.rows = Box::default();
    assert!(matches!(
        refused(&missing),
        Err(Refusal::Mismatch(Mismatch::Asserted { .. }))
    ));
    let mut slice = good.clone();
    let tables = slice.interpretation.tables.into_vec();
    slice.interpretation.tables = tables.into_iter().filter(|t| t.relation == root).collect();
    assert!(matches!(
        refused(&slice),
        Err(Refusal::Mismatch(Mismatch::Slice { .. }))
    ));

    let audit = case.theory.scope("audit").ok_or("missing audit scope")?;
    let changed = check_closure(
        &case.theory,
        root,
        &[case.graph[0], audit],
        &good,
        &mut ledger(CAP),
    );
    assert!(matches!(
        changed,
        Err(Refusal::Mismatch(Mismatch::Asserted { .. }))
    ));

    extra_rows(&case, good)
}

fn extra_rows(case: &Case, good: Closure) -> Result<()> {
    let inputs = case.inputs(0)?;
    let refused = |closure: &Closure| {
        check_closure(
            &case.theory,
            inputs.question.relation,
            &case.graph,
            closure,
            &mut ledger(CAP),
        )
    };
    // An extra negative row still leaves positive reach(0) out, and
    // its only required consequence, positive reach(2), already holds.
    let mut extra = good.clone();
    reach(&mut extra, Sign::Negative)?.rows =
        Box::new([Box::new([case.node(0)?]), Box::new([case.node(1)?])]);
    let judged = check(&inputs, &model(&extra), &mut ledger(CAP))?;
    assert_eq!(
        judged.finding(),
        Finding::Fails {
            positive: true,
            negative: false
        }
    );
    assert!(matches!(
        refused(&extra),
        Err(Refusal::Mismatch(Mismatch::Unfounded { .. }))
    ));

    // A closed model containing both signs at zero still refutes negative
    // reach(1), but it is no countermodel for the question at zero.
    let mut both = good;
    let table = reach(&mut both, Sign::Positive)?;
    let mut rows = table.rows.to_vec();
    rows.push(Box::new([case.node(0)?]));
    table.rows = rows.into();
    let closed = model(&both);
    let other = check(&case.inputs(1)?, &closed, &mut ledger(CAP))?;
    assert_eq!(
        other.finding(),
        Finding::Fails {
            positive: false,
            negative: true
        }
    );
    assert_eq!(
        check(&inputs, &closed, &mut ledger(CAP)),
        Err(Refusal::Mismatch(Mismatch::Holds))
    );
    Ok(())
}

/// Stop after delivering the opposing witness, before checking the
/// interpretation. Both the investigation and the lease hold a stop step.
pub(crate) fn interrupted(case: &Case, ceiling: u64, proof: &Evidence, steps: u64) -> Result<u64> {
    let (partial, spent) = case.ask(0, ceiling)?;
    assert!(matches!(
        partial.report.evaluation,
        Evaluation::Stopped(Stop::BudgetExhausted(_))
    ));
    assert_eq!(partial.report.information, Information::Undetermined);
    assert!(partial.report.countermodel.is_none());
    assert_eq!(partial.obligations.support, Side::Open);
    assert_eq!(partial.obligations.opposition, Side::Holds);
    assert_eq!(partial.receipt.spent.checking, steps);
    assert_eq!(partial.receipt.spent.output, proof.entries());
    assert_eq!(partial.surviving.len(), 1);
    let held = &partial.surviving[0];
    assert_eq!(&held.evidence, proof);
    assert_eq!(
        check(&case.inputs(0)?, proof, &mut ledger(CAP))?,
        held.judgment
    );
    Ok(spent)
}
