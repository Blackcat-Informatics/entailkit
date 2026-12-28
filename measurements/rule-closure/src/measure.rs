// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Engine steps at the public question and the two closure boundaries.

use std::collections::BTreeSet;
use std::io::Write;
use std::mem::{size_of, size_of_val};

use entailkit::{
    Body, Closure, Derivation, Evaluation, Evidence, Finding, Interpretation, Outcome, Side, Sign,
    Step, Stop,
};
use entailkit_datalog::{Halt, Materialization, saturate};
use entailkit_kernel::{Refusal, check, check_closure};

use crate::{CAP, Case, Result, controls, exact, ledger, propose};

/// Count the owned slices once, in addition to the inline certificate.
fn proof_storage(proof: &Derivation) -> usize {
    let mut bytes = size_of_val(&*proof.steps);
    for step in &proof.steps {
        if let Step::Rule {
            substitution,
            premises,
            ..
        } = step
        {
            bytes += size_of_val(&**substitution) + size_of_val(&**premises);
        }
    }
    bytes
}

fn table_storage(model: &Interpretation) -> usize {
    let mut bytes = size_of_val(&*model.tables);
    for table in &model.tables {
        bytes += size_of_val(&*table.rows);
        for row in &table.rows {
            bytes += size_of_val(&**row);
        }
    }
    bytes
}

/// The last applied search total is the final commit. Stop the second
/// pass in that commit to recover the previous applied total.
fn round(case: &Case, read: u64, search: u64) -> Result<u64> {
    let mut replay = ledger(read + search - 1);
    let mut state = Materialization::default();
    let root = case.query(0)?.relation;
    let stopped = saturate(&case.theory, root, &case.graph, &mut state, &mut replay);
    assert!(matches!(
        stopped,
        Err(Halt::Stopped(Stop::BudgetExhausted(_)))
    ));
    let spend = replay.spend();
    assert_eq!(spend.reading, read);
    assert_eq!(spend.total(), read + spend.search);
    let previous = replay.applied_at().ok_or("no previous commit")?;
    assert!(previous > 0 && previous <= spend.search && spend.search < search);
    Ok(search - previous)
}

fn completion(out: &mut impl Write, case: &Case) -> Result<(Closure, u64)> {
    let mut account = ledger(CAP);
    let closure = propose(case, &mut account)?;
    let cost = account.spend();
    assert_eq!(cost.total(), cost.reading + cost.search + cost.evidence);
    assert_eq!(account.applied_at(), Some(cost.search));
    let last = round(case, cost.reading, cost.search)?;
    exact(case, &closure, &mut account)?;
    let steps = account.spend().checking;
    let bytes = size_of::<Closure>()
        + table_storage(&closure.interpretation)
        + proof_storage(&closure.derivation);
    let root = case.query(0)?.relation;
    let short = check_closure(
        &case.theory,
        root,
        &case.graph,
        &closure,
        &mut ledger(steps - 1),
    );
    assert!(matches!(
        short,
        Err(Refusal::Stopped(Stop::BudgetExhausted(_)))
    ));
    writeln!(
        out,
        "closure reading={} search={} rebuild={} logging={} bytes={bytes} checking={steps} total={} round={last} below={}",
        cost.reading,
        cost.search,
        cost.reading + cost.search,
        cost.evidence,
        account.spend().total(),
        steps < last
    )?;
    Ok((closure, last))
}

/// Each side settles at most once, even if more than one certificate
/// establishes it. Every open side stays in the denominator.
fn grid(out: &mut impl Write, case: &Case) -> Result<(Outcome, u64)> {
    for exponent in 8..=20 {
        let limit = 1 << exponent;
        let (trial, spent) = case.ask(0, limit)?;
        let sides = trial.obligations;
        match trial.report.evaluation {
            Evaluation::Completed => {
                assert_eq!(sides.support, Side::Fails);
                assert_eq!(sides.opposition, Side::Holds);
            }
            Evaluation::Stopped(Stop::BudgetExhausted(_)) => {
                assert_eq!(sides.support, Side::Open);
                assert_ne!(sides.opposition, Side::Fails);
                assert!(trial.report.countermodel.is_none());
            }
            other => return Err(format!("unexpected outcome: {other:?}").into()),
        }
        let settled =
            u8::from(sides.support == Side::Fails) + u8::from(sides.opposition == Side::Holds);
        writeln!(
            out,
            "grant={limit} spent={spent} support={:?} opposition={:?} checked={settled}/2",
            sides.support, sides.opposition
        )?;
        if limit == CAP {
            assert_eq!(settled, 2, "hard cap reached before both checks");
            return Ok((trial, spent));
        }
    }
    Err("operating point missing from the grid".into())
}

fn witnesses(
    out: &mut impl Write,
    case: &Case,
    answer: &Outcome,
    total: u64,
    last: u64,
) -> Result<()> {
    let cost = answer.receipt.spent;
    let proof = answer
        .report
        .counterproof
        .as_ref()
        .ok_or("no opposing proof")?;
    let counter = answer
        .report
        .countermodel
        .as_ref()
        .ok_or("no countermodel")?;
    let (Body::Derivation(derivation), Body::Interpretation(model)) = (&proof.body, &counter.body)
    else {
        return Err("wrong certificate kinds".into());
    };
    let inputs = case.inputs(0)?;
    let mut meter = ledger(CAP);
    let opposed = check(&inputs, proof, &mut meter)?;
    assert_eq!(opposed.finding(), Finding::Holds(Sign::Negative));
    let first = meter.spend().checking;
    let failed = check(&inputs, counter, &mut meter)?;
    assert_eq!(
        failed.finding(),
        Finding::Fails {
            positive: true,
            negative: false
        }
    );
    assert_eq!(meter.spend().checking, cost.checking);
    let second = cost.checking - first;
    assert_eq!(cost.output, 1 + proof.entries() + counter.entries());

    // Leave no step for the next kernel check. The lease's final
    // output step becomes a stop. One budget step stays reserved.
    let limit = total - second - counter.entries() + 1;
    let stopped = controls::interrupted(case, limit, proof, first)?;
    writeln!(
        out,
        "query admission={} reading={} search={} logging={} checking={} output={} total={total}",
        total - cost.total() + cost.admission,
        cost.reading,
        cost.search,
        cost.evidence,
        cost.checking,
        cost.output
    )?;
    writeln!(
        out,
        "opposition bytes={} checking={first} below={}",
        size_of::<Evidence>() + proof_storage(derivation),
        first < last
    )?;
    writeln!(
        out,
        "countermodel bytes={} checking={second} below={}",
        size_of::<Evidence>() + table_storage(model),
        second < last
    )?;
    writeln!(
        out,
        "stop grant={limit} spent={stopped} support=Open opposition=Holds checked=1/2"
    )?;
    Ok(())
}

/// On both measured shapes the paths from zero reach precisely the other
/// nodes. Compare the edge table too, so a translation error cannot pass
/// by preserving the answer at zero.
fn inventory(
    case: &Case,
    nodes: usize,
    edges: &[(usize, usize)],
    model: &Interpretation,
) -> Result<()> {
    let terms = (0..nodes)
        .map(|i| case.node(i))
        .collect::<Result<Vec<_>>>()?;
    let mut expected = BTreeSet::new();
    for &(i, j) in edges {
        expected.insert(("edge", Sign::Positive, vec![terms[i], terms[j]]));
    }
    for (i, &term) in terms.iter().enumerate() {
        let sign = if i == 0 {
            Sign::Negative
        } else {
            Sign::Positive
        };
        expected.insert(("reach", sign, vec![term]));
    }
    for table in &model.tables {
        let name = case.theory.terms().symbol_name(table.relation)?;
        for row in &table.rows {
            assert!(
                expected.remove(&(name, table.sign, row.to_vec())),
                "unexpected row in {name}"
            );
        }
    }
    assert!(expected.is_empty(), "missing rows {expected:?}");
    Ok(())
}

pub(crate) fn run(out: &mut impl Write) -> Result<()> {
    for shape in ["chain", "fan"] {
        for nodes in [8, 32, 128] {
            let mut edges = Vec::new();
            for i in 1..nodes {
                if shape == "chain" {
                    edges.push((i - 1, i));
                } else {
                    edges.extend([(0, i), (i, i)]);
                }
            }
            let case = Case::new(nodes, &edges, &[(Sign::Negative, 0)], true)?;
            writeln!(out, "{shape}-{nodes} snapshot={}", case.theory.snapshot())?;
            let (answer, total) = grid(out, &case)?;
            let (closure, last) = completion(out, &case)?;
            inventory(&case, nodes, &edges, &closure.interpretation)?;
            witnesses(out, &case, &answer, total, last)?;
        }
    }
    Ok(())
}
