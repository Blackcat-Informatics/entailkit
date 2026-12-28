// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Choose one permitted test. No result authorizes an action.

mod check;
mod inventory;
mod search;
#[cfg(test)]
mod tests;

use inventory::{Domain, Reading};
use search::{Method, Predictions};
use std::io::{self, Write};

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Request,
    Coverage,
    Permission,
    Prediction,
    Witness,
    Bound,
    Exhausted,
}

impl From<std::num::TryFromIntError> for Fault {
    fn from(_: std::num::TryFromIntError) -> Self {
        Self::Request
    }
}

#[derive(Default)]
struct Budget {
    left: u32,
    spent: [u32; 5],
}

impl Budget {
    fn pay(&mut self, charge: Charge, amount: u32) -> Result<(), Fault> {
        self.left = self.left.checked_sub(amount).ok_or(Fault::Exhausted)?;
        self.spent[charge as usize] += amount;
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Charge {
    Prepare,
    Search,
    Log,
    Check,
    Deliver,
}

struct Plan {
    clear: bool,
    method: Method,
    share: bool,
    limit: u32,
}

struct Investigation<'a> {
    plan: &'a Plan,
    budget: Budget,
    output: Vec<u8>,
}

impl Investigation<'_> {
    fn ask(
        &mut self,
        key: [u8; 3],
        domain: Domain,
        rows: &[Reading],
        predictions: &mut Predictions,
    ) -> Result<(), Fault> {
        self.budget.pay(Charge::Prepare, 1)?;
        self.budget.pay(Charge::Check, u32::try_from(rows.len())?)?;
        self.budget.pay(Charge::Deliver, 1)?;
        let mut checked = check::Record::new(domain, rows);
        let outcome = search::choose(
            self.plan.method,
            predictions,
            &mut checked,
            &mut self.budget,
        );
        self.output.extend(key);
        self.output.extend(checked.summary());
        self.output.extend(checked.proofs().iter().flatten());
        outcome
    }

    fn solve(&mut self, mut input: &[u8]) -> Result<(), Fault> {
        let colors = inventory::colors();
        let mut table = Predictions::new(self.plan.share);
        for (task, tests) in [0x19, 0x39, 0x09].into_iter().enumerate() {
            self.ask(
                [16, 0, u8::try_from(task)?],
                Domain::observations(tests),
                &colors,
                &mut table,
            )?;
        }
        for shape in 0..16 {
            for condition in [0, 1, 2, 4, 3] {
                if shape < 8 && condition != 0 {
                    break;
                }
                let rows = inventory::admit(
                    &mut input,
                    self.plan.clear,
                    shape,
                    condition,
                    &mut self.budget,
                )?;
                let mut table = Predictions::new(self.plan.share);
                self.ask(
                    [shape, condition, 0],
                    Domain::observations(63),
                    &rows,
                    &mut table,
                )?;
                self.ask(
                    [shape, condition, 1],
                    Domain::challenge(),
                    &rows,
                    &mut table,
                )?;
            }
        }
        if !input.is_empty() {
            return Err(Fault::Coverage);
        }
        Ok(())
    }
}

fn batch(plan: &Plan, input: &[u8]) -> Result<Vec<u8>, Fault> {
    let mut run = Investigation {
        plan,
        budget: Budget {
            left: plan.limit,
            ..Budget::default()
        },
        output: vec![0; 26],
    };
    run.budget.pay(Charge::Deliver, 1)?;
    run.output[24] = u8::from(plan.clear);
    run.output[25] = match run.solve(input) {
        Ok(()) => 0,
        Err(Fault::Exhausted) => 1,
        Err(error) => return Err(error),
    };
    let charges = run.budget.spent.into_iter().chain([run.budget.left]);
    for (word, n) in run.output[..24]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(charges)
    {
        *word = n.to_le_bytes();
    }
    Ok(run.output)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [policy, algorithm, sharing, limit, path, repeats] = args.as_slice() else {
        return Err("expected policy, method, mode, grant, evidence path and batch count".into());
    };
    let plan = Plan {
        clear: match policy.as_str() {
            "support" => false,
            "clear" => true,
            _ => return Err("invalid policy".into()),
        },
        method: match algorithm.as_str() {
            "scan" => Method::Scan,
            "overlap" => Method::Overlap,
            "bound" => Method::Bound,
            "split" => Method::Split,
            _ => return Err("invalid method".into()),
        },
        share: match sharing.as_str() {
            "shared" => true,
            "separate" => false,
            _ => return Err("invalid mode".into()),
        },
        limit: limit.parse()?,
    };
    let count: u8 = repeats.parse()?;
    if plan.limit == 0 || count > 64 || std::fs::metadata(path)?.len() > 65536 {
        return Err("invalid grant, batch count or source size".into());
    }
    let input = std::fs::read(path)?;
    let start = std::time::Instant::now();
    let mut previous = None;
    for _ in 0..count {
        let result = batch(&plan, std::hint::black_box(&input))
            .map_err(|fault| format!("invalid study evidence {fault:?}"))?;
        if previous.as_ref().is_some_and(|raw| raw != &result) {
            return Err("inconsistent repeats".into());
        }
        previous = Some(result);
    }
    if let Some(bytes) = previous {
        #[expect(
            clippy::disallowed_methods,
            reason = "the study owns the evidence pipe"
        )]
        let mut stream = io::stdout().lock();
        stream.write_all(&bytes)?;
        stream.flush()?;
    }
    let elapsed = start.elapsed().as_nanos();
    let status = std::fs::read_to_string("/proc/self/status")?;
    let high = status
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .ok_or("no memory counter")?;
    let kib: u64 = high
        .split_whitespace()
        .nth(1)
        .ok_or("no memory reading")?
        .parse()?;
    #[expect(
        clippy::disallowed_methods,
        reason = "the host collects measurement counters separately"
    )]
    let mut counters = io::stderr().lock();
    writeln!(counters, "{elapsed} {}", kib * 1024)?;
    Ok(())
}
