// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The evidence of a signed answer and an exact closure on the same graph.

mod controls;
mod input;
mod measure;
mod oracle;

use std::io::{self, Write};

use entailkit::{Amounts, Closure, Evaluation, Interpretation, Side, Sign};
use entailkit_datalog::{Materialization, saturate};
use entailkit_kernel::check_closure;
use entailkit_session::{Cancellation, Ledger};

use input::Case;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const CAP: u64 = 1 << 20;

fn ledger(limit: u64) -> Ledger {
    Ledger::new(limit, Amounts::UNBOUNDED, &Cancellation::new())
}

fn propose(case: &Case, account: &mut Ledger) -> Result<Closure> {
    let mut state = Materialization::default();
    let root = case.query(0)?.relation;
    Ok(
        saturate(&case.theory, root, &case.graph, &mut state, account)
            .map_err(|error| format!("closure unavailable: {error:?}"))?,
    )
}

fn exact(case: &Case, closure: &Closure, account: &mut Ledger) -> Result<()> {
    let relation = case.query(0)?.relation;
    let checked = check_closure(&case.theory, relation, &case.graph, closure, account)?;
    assert_eq!(checked.snapshot(), case.theory.snapshot());
    assert_eq!(checked.scopes(), case.graph);
    assert_eq!(checked.relation(), relation);
    Ok(())
}

/// Translate the checked inventory back into the oracle's eight atoms.
fn atoms(case: &Case, model: &Interpretation) -> Result<u8> {
    let nodes = [case.node(0)?, case.node(1)?];
    let index = |term| {
        nodes
            .iter()
            .position(|&node| node == term)
            .ok_or("foreign node")
    };
    let mut seen = 0;
    assert_eq!(model.tables.len(), 3);
    for table in &model.tables {
        let name = case.theory.terms().symbol_name(table.relation)?;
        for row in &table.rows {
            let bit = match (name, table.sign, &**row) {
                ("edge", Sign::Positive, [x, y]) => 2 * index(*x)? + index(*y)?,
                ("reach", Sign::Positive, [x]) => 4 + index(*x)?,
                ("reach", Sign::Negative, [x]) => 6 + index(*x)?,
                _ => return Err("unexpected ground atom".into()),
            };
            seen |= 1_u8 << bit;
        }
    }
    Ok(seen)
}

fn exhaustive() -> Result<()> {
    for premises in 0..=u8::MAX {
        let expected = oracle::least(premises);
        let mut edges = Vec::new();
        let mut stated = Vec::new();
        for i in 0..2 {
            for j in 0..2 {
                if premises & (1 << (2 * i + j)) != 0 {
                    edges.push((i, j));
                }
            }
            for (sign, offset) in [(Sign::Positive, 4), (Sign::Negative, 6)] {
                if premises & (1 << (offset + i)) != 0 {
                    stated.push((sign, i));
                }
            }
        }
        let case = Case::new(2, &edges, &stated, true)?;
        let mut account = ledger(CAP);
        let closure = propose(&case, &mut account)?;
        exact(&case, &closure, &mut account)?;
        assert_eq!(
            atoms(&case, &closure.interpretation)?,
            expected,
            "premises {premises}"
        );
        let status = |bit: usize| {
            if expected & (1 << bit) == 0 {
                Side::Fails
            } else {
                Side::Holds
            }
        };
        for i in 0..2 {
            let (outcome, _) = case.ask(i, CAP)?;
            assert_eq!(outcome.report.evaluation, Evaluation::Completed);
            assert_eq!(outcome.obligations.support, status(4 + i));
            assert_eq!(outcome.obligations.opposition, status(6 + i));
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement binary owns its output stream"
    )]
    let mut out = io::stdout().lock();
    exhaustive()?;
    writeln!(
        out,
        "oracle premises=256 worlds_per_program=256 signed_queries=512 exact=256"
    )?;
    controls::damaged()?;
    writeln!(out, "controls passed")?;
    measure::run(&mut out)?;
    out.flush()?;
    Ok(())
}
