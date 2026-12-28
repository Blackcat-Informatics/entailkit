// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Public investigations with one aggregate balance per trace.

mod resume;

pub(crate) use resume::supplement;

use crate::{
    CAP, Result,
    native::{Native, scopes},
    trace::{Edit, Signs, TRACE},
};
use entailkit::{
    Cancellation, Continuation, Evaluation, Information, Investigation, Outcome, Side, Stop,
};
use std::io::Write;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Grant {
    Full,
    Minimal,
    Cancel,
}

fn attempt(
    home: &mut Investigation<'_>,
    held: Option<Continuation>,
    edit: Edit,
    mode: Grant,
    limit: u64,
) -> Result<Outcome> {
    let selection = scopes(edit);
    let cancel = Cancellation::new();
    let balance = home.statement().balance;
    let amount = if mode == Grant::Minimal {
        // Question, explicit negation, each selected scope, and one stop.
        3 + selection.scopes.len() as u64
    } else {
        balance.remaining.min(limit)
    };
    let branch = match held {
        None => home.begin(&selection, amount, &cancel),
        Some(c) => home.extend(c, &selection, amount, &cancel),
    }?;
    let leased = home.statement().balance;
    assert_eq!(leased.reserved, balance.reserved + amount);
    assert_eq!(leased.remaining + amount, balance.remaining);
    if mode == Grant::Cancel {
        cancel.cancel();
    }
    let answer = home
        .run(branch)
        .map_err(|refused| format!("foreign branch with lease {}", refused.lease()))?;
    let after = home.statement().balance;
    assert_eq!(after.reserved, balance.reserved);
    assert_eq!(answer.receipt.reserved, amount);
    assert!(answer.receipt.spent.total() <= amount);
    assert_eq!(
        after.spent.total(),
        balance.spent.total() + answer.receipt.spent.total()
    );
    assert_eq!(
        after.remaining + after.spent.total(),
        balance.remaining + balance.spent.total()
    );
    Ok(answer)
}

fn verify(answer: &Outcome, expected: Signs) -> Result<()> {
    let sides = answer.obligations;
    let mut settled = 0;
    for (side, truth) in [(sides.support, expected.0), (sides.opposition, expected.1)] {
        if side != Side::Open {
            assert_eq!(side == Side::Holds, truth, "false signed answer");
            settled += 1;
        }
    }
    match answer.report.evaluation {
        Evaluation::Completed => {
            assert_eq!(settled, 2);
            let information = match expected {
                Signs(false, false) => Information::Neither,
                Signs(true, false) => Information::Supported,
                Signs(false, true) => Information::Opposed,
                Signs(true, true) => Information::Both,
            };
            assert_eq!(answer.report.information, information);
            assert_ne!(answer.receipt.evidence, [] as [entailkit::Digest; 0]);
        }
        Evaluation::Stopped(_) => {
            assert_eq!(answer.report.information, Information::Undetermined);
            if settled != 0 {
                assert_ne!(answer.surviving, [] as [entailkit::Checked; 0]);
            }
        }
        other => return Err(format!("unexpected evaluation {other:?}").into()),
    }
    Ok(())
}

pub(crate) fn schedule(
    out: &mut impl Write,
    case: &Native,
    interrupted: bool,
    expected: &[Signs],
) -> Result<()> {
    let mut home = Investigation::open(&case.engine, &case.theory, case.request(CAP))?;
    let mut held = None;
    let modes = if interrupted {
        &[Grant::Cancel, Grant::Minimal, Grant::Minimal, Grant::Full][..]
    } else {
        &[Grant::Full][..]
    };
    let open = home.statement().balance.spent.total();
    writeln!(out, "trace interrupted={interrupted} cap={CAP} open={open}")?;
    assert_eq!(TRACE.len(), expected.len());
    for (edit, &expected) in TRACE.into_iter().zip(expected) {
        for &mode in modes {
            let answer = attempt(&mut home, held, edit, mode, CAP)?;
            verify(&answer, expected)?;
            if mode != Grant::Full {
                assert_eq!(answer.obligations.support, Side::Open);
                assert_eq!(answer.obligations.opposition, Side::Open);
            }
            let receipt = &answer.receipt;
            let spent = receipt.spent;
            let end = match mode {
                Grant::Cancel => {
                    assert_eq!(receipt.evaluation, Evaluation::Stopped(Stop::Cancelled));
                    "cancelled"
                }
                Grant::Minimal => {
                    assert!(matches!(
                        receipt.evaluation,
                        Evaluation::Stopped(Stop::BudgetExhausted(_))
                    ));
                    assert_eq!(spent.total(), receipt.reserved);
                    "limit"
                }
                Grant::Full => {
                    assert_eq!(receipt.evaluation, Evaluation::Completed);
                    "complete"
                }
            };
            let statement = home.statement();
            let sum = statement.balance.spent.total();
            let left = statement.balance.remaining;
            let reserved = statement.balance.reserved;
            assert_eq!(sum + left + reserved, CAP);
            writeln!(
                out,
                "attempt edit={} end={end} lease={} admit={} read={} maintain={} search={} log={} check={} output={} stop={} replay={} useful={} cumulative={sum} reserved={reserved} left={left} support={:?} opposition={:?}",
                edit.name,
                receipt.reserved,
                spent.admission,
                spent.reading,
                spent.maintenance,
                spent.search,
                spent.evidence,
                spent.checking,
                spent.output,
                spent.stop,
                receipt.replayed,
                receipt.useful,
                answer.obligations.support,
                answer.obligations.opposition
            )?;
            held = Some(answer.report.continuation.ok_or("lost continuation")?);
        }
    }
    let totals = home.statement();
    assert!(totals.balance.spent.maintenance > 0);
    writeln!(
        out,
        "total interrupted={interrupted} attempts={} spend={} replay={} idle={} native_peak={:?} native_retained={:?}",
        home.receipts().len(),
        totals.balance.spent.total(),
        totals.replayed,
        totals.idle,
        totals.peak_memory,
        totals.retained_state
    )?;
    Ok(())
}

pub(crate) fn grid(out: &mut impl Write, case: &Native, expected: Signs) -> Result<()> {
    for power in 8..=22 {
        let steps = 1 << power;
        let mut home = Investigation::open(&case.engine, &case.theory, case.request(steps))?;
        let response = attempt(&mut home, None, TRACE[1], Grant::Full, CAP)?;
        verify(&response, expected)?;
        let complete = response.report.evaluation == Evaluation::Completed;
        if !complete {
            assert!(matches!(
                response.report.evaluation,
                Evaluation::Stopped(Stop::BudgetExhausted(_))
            ));
        }
        if steps == CAP {
            assert!(complete);
        }
        let spend = home.statement().balance.spent.total();
        assert!(spend <= steps);
        writeln!(
            out,
            "grid steps={steps} spend={spend} complete={complete} support={:?} opposition={:?}",
            response.obligations.support, response.obligations.opposition
        )?;
    }
    Ok(())
}
