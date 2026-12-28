// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Predict finite inventories before joining any external answers.

mod accounts;

use accounts::{Account, Profile, Records};
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::str::SplitWhitespace;

#[derive(Debug, Clone, Copy)]
enum Fault {
    Invalid,
    Stop,
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Fault {}
type Checked<T> = Result<T, Fault>;

struct Budget {
    left: usize,
}
impl Budget {
    fn take(&mut self, n: usize) -> Checked<()> {
        self.left = self.left.checked_sub(n).ok_or(Fault::Stop)?;
        Ok(())
    }
}

struct Input<'a>(SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> Checked<&'a str> {
        self.0.next().ok_or(Fault::Invalid)
    }
    fn number(&mut self) -> Checked<usize> {
        self.word()?.parse().map_err(|_malformed| Fault::Invalid)
    }
    fn byte(&mut self) -> Checked<u8> {
        match self.word()?.as_bytes() {
            [x] => Ok(*x),
            _ => Err(Fault::Invalid),
        }
    }
    fn finish(&mut self) -> Checked<()> {
        match self.0.next() {
            None => Ok(()),
            Some(_) => Err(Fault::Invalid),
        }
    }
}

fn best_test<'a>(
    rows: &[Profile<'a>],
    tests: &[(&'a str, usize)],
    b: &mut Budget,
) -> Checked<(&'a str, usize, usize)> {
    let mut best = (rows.len(), 0, "none");
    for &(name, price) in tests {
        let mut groups = BTreeMap::new();
        for row in rows {
            b.take(2)?;
            *groups.entry(row.outcomes[name]).or_insert(0) += 1;
        }
        let worst = groups.into_values().max().ok_or(Fault::Invalid)?;
        best = best.min((worst, price, name));
    }
    Ok((best.2, best.1, best.0))
}

fn decide(rows: &[Profile<'_>], test: &str, value: &str, b: &mut Budget) -> Checked<String> {
    let mut kept = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        b.take(2)?;
        let observed = if test == "message" {
            "alone"
        } else {
            row.outcomes.get(test).ok_or(Fault::Invalid)?
        };
        if observed == value {
            kept.push((i, row.score));
        }
    }
    let mut ranks = Vec::new();
    for &(i, score) in &kept {
        let (mut low, mut high) = (1, 0);
        for &(_, other) in &kept {
            b.take(1)?;
            low += usize::from(other > score);
            high += usize::from(other >= score);
        }
        b.take(1)?;
        ranks.push(format!("{i}:{low}:{high}"));
    }
    // Prepay the outside checks of membership for every candidate,
    // each returned interval and the atomic delivery of one inventory.
    b.take(2 * rows.len() + kept.len() + 1)?;
    Ok(format!("answer {test} {value} {}", ranks.join(" ")))
}

fn predict(input: &mut Input<'_>, b: &mut Budget, output: &mut Vec<String>) -> Checked<()> {
    let independent = match input.word()? {
        "inverse" => false,
        "independence" => true,
        _ => return Err(Fault::Invalid),
    };
    let mut records = Records::default();
    let tokens = input.number()?;
    for _ in 0..tokens {
        b.take(1)?;
        let id = input.byte()?;
        let atom = input.byte()?;
        let sign = input.byte()?;
        let kind = input.byte()?;
        let parent = input.byte()?;
        if parent != b'-' {
            b.take(2)?;
        }
        records.insert(id, atom, sign, kind, parent)?;
    }
    let mut tests = Vec::new();
    for _ in 0..input.number()? {
        b.take(1)?;
        tests.push((input.word()?, input.number()?));
    }
    let mut profiles = Vec::new();
    for _ in 0..input.number()? {
        b.take(1)?;
        let row = Account {
            file: input.word()?,
            members: input.word()?,
            readable: input.word()?,
            allowed: input.word()?,
            used: input.word()?,
            frame: input.word()?,
            response: input.word()?,
        };
        profiles.push(row.evaluate(&records, &tests, independent, b)?);
    }
    let (name, cost, worst) = best_test(&profiles, &tests, b)?;
    // The outside checker indexes the active tokens, revisits each
    // candidate and repeats its vote scan. Pay for four comparisons
    // per profile and one for the recommended test with its price.
    let visits: usize = profiles.iter().map(|p| p.replay_visits).sum();
    b.take(tokens + visits + 5 * profiles.len() + 1)?;
    output.push(format!("choose {name} {cost} {worst}"));
    for profile in &profiles {
        output.push(format!("profile {}", profile.evidence));
    }
    for _ in 0..input.number()? {
        let answer = decide(&profiles, input.word()?, input.word()?, b)?;
        output.push(answer);
    }
    input.finish()
}

// Two worlds. The actual state is dark. The speaker at the lit state
// believes the light is on. The receiver initially admits both states.
fn forward(input: &mut Input<'_>, b: &mut Budget, output: &mut Vec<String>) -> Checked<()> {
    for _ in 0..input.number()? {
        b.take(1)?;
        let held = match input.byte()? {
            b'+' => 1,
            b'-' => 0,
            _ => return Err(Fault::Invalid),
        };
        let speaker = [held, 1];
        let mut receiver = 0;
        for (state, &alternative) in speaker.iter().enumerate() {
            b.take(1)?;
            if alternative == 1 {
                receiver |= 1 << state;
            }
        }
        b.take(3)?;
        output.push(format!("belief {} {receiver}", speaker[0]));
    }
    input.finish()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut line = String::new();
    io::stdin().read_to_string(&mut line)?;
    let mut input = Input(line.split_whitespace());
    let ceiling = input.number()?;
    let mut budget = Budget {
        left: ceiling.checked_sub(1).ok_or(Fault::Invalid)?,
    };
    let mut output = Vec::new();
    let result = match input.word()? {
        "predict" => predict(&mut input, &mut budget, &mut output),
        "forward" => forward(&mut input, &mut budget, &mut output),
        _ => return Err(Fault::Invalid.into()),
    };
    let status = match result {
        Ok(()) => {
            budget.left += 1;
            "complete"
        }
        Err(Fault::Stop) => "stop",
        Err(e) => return Err(e.into()),
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "the finite predictor owns its response pipe"
    )]
    let mut out = io::stdout().lock();
    for row in output {
        writeln!(out, "{row}")?;
    }
    writeln!(
        out,
        "end {status} {} {}",
        ceiling - budget.left,
        budget.left
    )?;
    out.flush()?;
    Ok(())
}
