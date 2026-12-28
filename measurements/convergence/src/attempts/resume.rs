// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Repeated stops inside evaluation. A stopped attempt never exports a row.

use super::{Grant, attempt, verify};
use crate::{
    CAP, Result,
    native::{Native, scopes},
    trace::{Edit, Signs, TRACE},
};
use entailkit::{Cancellation, Evaluation, Information, Investigation, Outcome, Side, Stop};
use std::io::Write;

fn recheck(home: &Investigation<'_>, edit: Edit, outcome: &Outcome) -> Result<u64> {
    assert_eq!(outcome.report.information, Information::Undetermined);
    let before = home.statement().balance.spent;
    let selected = scopes(edit);
    let sides = outcome.obligations;
    // In this fragment interpretations come last. A stop can preserve
    // a positive or negative derivation, but cannot decide absence.
    assert_ne!(sides.support, Side::Fails);
    assert_ne!(sides.opposition, Side::Fails);
    let mut support = false;
    let mut opposition = false;
    for held in &outcome.surviving {
        let available = home.statement().balance.remaining;
        let judgment = home.verify(&held.evidence, &selected, available, &Cancellation::new())?;
        assert_eq!(judgment, held.judgment);
        support |= judgment.supported() == Some(true);
        opposition |= judgment.opposed() == Some(true);
    }
    assert_eq!(sides.support == Side::Holds, support);
    assert_eq!(sides.opposition == Side::Holds, opposition);
    Ok(home.statement().balance.spent.total() - before.total())
}

#[derive(Default)]
struct Counts {
    stops: usize,
    partial: usize,
    repeated: usize,
    extra: u64,
    carried: u64,
}

impl Counts {
    fn record(
        &mut self,
        out: &mut impl Write,
        home: &Investigation<'_>,
        edit: Edit,
        answer: &Outcome,
        number: usize,
    ) -> Result<bool> {
        let receipt = &answer.receipt;
        let report = answer.report.attempt.ok_or("no work record")?;
        let spent = receipt.spent;
        assert_eq!(report.carried.steps, self.carried);
        assert_eq!(report.work.steps, self.carried + spent.work().steps);
        self.carried = report.work.steps;
        let complete = receipt.evaluation == Evaluation::Completed;
        let check = if complete {
            0
        } else {
            assert!(matches!(
                receipt.evaluation,
                Evaluation::Stopped(Stop::BudgetExhausted(_))
            ));
            self.stops += 1;
            self.partial += usize::from(!answer.surviving.is_empty());
            self.repeated +=
                usize::from(number > 1 && report.carried.steps > 0 && spent.work().steps > 0);
            recheck(home, edit, answer)?
        };
        self.extra += check;
        let balance = home.statement().balance;
        assert_eq!(
            balance.spent.total() + balance.reserved + balance.remaining,
            CAP
        );
        writeln!(
            out,
            "lease edit={} i={number} grant={} carried={} work={} admit={} read={} maintain={} search={} log={} check={} output={} stop={} complete={complete} support={:?} opposition={:?} surviving={} recheck={check} replay={} useful={} cumulative={} reserved={} left={}",
            edit.name,
            receipt.reserved,
            report.carried.steps,
            report.work.steps,
            spent.admission,
            spent.reading,
            spent.maintenance,
            spent.search,
            spent.evidence,
            spent.checking,
            spent.output,
            spent.stop,
            answer.obligations.support,
            answer.obligations.opposition,
            answer.surviving.len(),
            receipt.replayed,
            receipt.useful,
            balance.spent.total(),
            balance.reserved,
            balance.remaining
        )?;
        Ok(complete)
    }
}

fn schedule(out: &mut impl Write, case: &Native, expected: &[Signs], start: u64) -> Result<Counts> {
    let mut home = Investigation::open(&case.engine, &case.theory, case.request(CAP))?;
    let mut held = None;
    let mut counts = Counts::default();
    let open = home.statement().balance.spent.total();
    writeln!(out, "schedule start={start} cap={CAP} open={open}")?;
    assert_eq!(expected.len(), TRACE.len());
    for (edit, &truth) in TRACE.into_iter().zip(expected) {
        let mut limit = start;
        for number in 1..=16 {
            let parent = home.receipts().len().checked_sub(1);
            let answer = attempt(&mut home, held, edit, Grant::Full, limit)?;
            assert_eq!(answer.receipt.parent, parent);
            verify(&answer, truth)?;
            let done = counts.record(out, &home, edit, &answer, number)?;
            held = Some(answer.report.continuation.ok_or("missing continuation")?);
            if done {
                break;
            }
            if number == 16 {
                return Err(format!("{} still open after 16 leases", edit.name).into());
            }
            if number >= 3 {
                limit *= 2;
            }
        }
    }
    let total = home.statement();
    assert!(counts.stops > 0);
    writeln!(
        out,
        "end start={start} attempts={} stops={} repeated={} partial={} recheck={} spend={} replay={} idle={}",
        home.receipts().len(),
        counts.stops,
        counts.repeated,
        counts.partial,
        counts.extra,
        total.balance.spent.total(),
        total.replayed,
        total.idle
    )?;
    Ok(counts)
}

pub(crate) fn supplement(
    out: &mut impl Write,
    case: &Native,
    expected: &[Signs],
    n: usize,
    cycle: bool,
) -> Result<()> {
    // The boundary grant is one step below the uninterrupted oppose
    // spend, which includes the final delivery step.
    let (short, boundary) = match n {
        3 => (90, [171, 181]),
        8 => (220, [386, 396]),
        32 => (1000, [1418, 1428]),
        _ => return Err("unregistered size".into()),
    };
    let low = schedule(out, case, expected, short)?;
    let high = schedule(out, case, expected, boundary[usize::from(cycle)])?;
    assert!(low.repeated + high.repeated > 0);
    assert!(high.partial > 0);
    Ok(())
}
