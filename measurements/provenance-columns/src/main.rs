// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measures a rule and a proof height for each fact against no provenance
//! and full dependency recording. The README states the question and the
//! comparison, and gives the commands that run the program.

use std::env;
use std::fs;
use std::process::ExitCode;
use std::time::Instant;

use entailkit::{Explanation, Report};
use entailkit_relations::lines;

use crate::engine::{Case, explained};
use crate::evaluate::{Arm, State};
use crate::explain::{bytes, explanation, form};
use crate::heights::{Heights, semi_naive};
use crate::input::{Atom, Input, atom};
use crate::tally::{Spent, Tally, text};

mod engine;
mod evaluate;
mod explain;
mod heights;
mod input;
mod ledger;
mod program;
mod reference;
mod tally;

/// The nodes of the two sizes of each input.
const SIZES: [usize; 2] = [128, 512];
/// The timed runs of one arm on one input.
const RUNS: usize = 5;
/// The bound on the work of a candidate, in tenths of that of `none`.
const BOUND: u64 = 13;
/// The names of the phases in the order of [`Measured::phases`].
const PHASES: [&str; 5] = [
    "evaluation",
    "explain-before",
    "withdrawal",
    "explain-after",
    "rebuild",
];

/// The shapes of the large inputs.
type Family = (&'static str, fn(usize) -> Input);
const FAMILIES: [Family; 3] = [
    ("deep", Input::deep),
    ("bulk", Input::bulk),
    ("layered", Input::layered),
];

/// The large inputs, each as its name, its family and its nodes.
fn inputs() -> impl Iterator<Item = (String, Family, usize)> {
    let sized =
        |family: Family| SIZES.map(|nodes| (format!("{}-{nodes}", family.0), family, nodes));
    FAMILIES.into_iter().flat_map(sized)
}

/// A large input with its questions and its reference heights.
struct Subject {
    name: String,
    case: Case,
    /// The heights before and after the withdrawal.
    references: [Heights; 2],
    /// The questions before and after the withdrawal.
    questions: [Atom; 2],
}

impl Subject {
    fn new(name: String, family: &str, nodes: usize, input: &Input) -> Spent<Self> {
        let references = [semi_naive(input, true), semi_naive(input, false)];
        let farthest = |at: usize, node| {
            let found = references[at].farthest("path", node);
            found.ok_or("no fact to explain")
        };
        let questions = if family == "layered" {
            [atom("q", [0, nodes - 1]), atom("q", [0, nodes - 1])]
        } else {
            [farthest(0, 0)?, farthest(1, 1)?]
        };
        Ok(Self {
            case: Case::new(input, &questions)?,
            name,
            references,
            questions,
        })
    }
}

/// What one arm did on one input.
#[derive(Debug, PartialEq, Eq)]
struct Measured {
    phases: [Tally; 5],
    /// What the report prints of the explanations.
    proofs: Vec<String>,
    facts: [u64; 2],
    commits: u64,
    runs: u64,
    provenance: u64,
    waiting: u64,
}

/// Explains a question from a state and checks the result against the
/// kernel, the reference height and the engine's own explanation.
fn prove(
    subject: &Subject,
    state: &State<'_>,
    at: usize,
    own: &Explanation,
    tally: &mut Tally,
) -> Spent<String> {
    let (case, question, audit) = (&subject.case, &subject.questions[at], at == 0);
    let place = case.row(state.program, question)?;
    let (node, row) = place.ok_or("a question without a row")?;
    let steps = &mut tally.logging;
    let scopes = case.scopes(audit);
    let found = explanation(&case.theory, state, scopes, (node, &row), steps)?;
    let found = found.ok_or("a question without an explanation")?;
    let same = form(&found) == form(own);
    let (ordered, levels) = bytes(&found);
    let count = found.derivation.steps.len();
    let checked = case.check(question, audit, found)?;
    let reference = subject.references[at].of(question);
    let result = match checked {
        Ok((height, steps)) if Some(u64::from(height)) == reference && same => {
            format!("accepted height={height} checking={steps}")
        }
        other => format!("REFUSED {other:?} reference={reference:?} same={same}"),
    };
    Ok(format!(
        "question={question} steps={count} step_bytes={ordered} level_bytes={levels} {result}"
    ))
}

/// Runs one arm on one input once.
fn measure(subject: &Subject, arm: Arm, own: &[Explanation; 2]) -> Spent<Measured> {
    let case = &subject.case;
    let program = arm.program(&case.theory)?;
    let mut phases = [Tally::default(); 5];
    let [evaluation, before, withdrawal, after, rebuild] = &mut phases;
    let mut state = State::evaluate(&program, arm, case.scopes(true), evaluation)?;
    reference::holds(case, &state, &subject.references[0])?;
    let (runs, provenance) = state.bytes();
    let commits = state.commits;
    let mut facts = [state.facts(), 0];
    let mut proofs = Vec::new();
    if arm != Arm::None {
        proofs.push(prove(subject, &state, 0, &own[0], before)?);
    }
    state.withdraw(case.scopes(false), withdrawal)?;
    reference::holds(case, &state, &subject.references[1])?;
    facts[1] = state.facts();
    if arm != Arm::None {
        proofs.push(prove(subject, &state, 1, &own[1], after)?);
        if subject.references[1].of(&subject.questions[0]).is_none() {
            let place = case.row(&program, &subject.questions[0])?;
            if let Some((node, row)) = place
                && state.find(node, &row, &mut 0)?.is_some()
            {
                return Err("a withdrawn fact is still explained".to_string());
            }
        }
    }
    let control = State::evaluate(&program, arm, case.scopes(false), rebuild)?;
    if control.rows()? != state.rows()? {
        return Err("a rebuild holds other facts".to_string());
    }
    Ok(Measured {
        phases,
        proofs,
        facts,
        commits,
        runs,
        provenance,
        waiting: state.waiting.max(control.waiting),
    })
}

/// The median times of the evaluation, the withdrawal and the rebuild. No
/// time includes the destruction of a state.
fn times(subject: &Subject, arm: Arm) -> Spent<[u128; 3]> {
    let program = arm.program(&subject.case.theory)?;
    let mut taken = [const { Vec::new() }; 3];
    for _ in 0..RUNS {
        let mut free = Tally::default();
        let started = Instant::now();
        let mut state = State::evaluate(&program, arm, subject.case.scopes(true), &mut free)?;
        taken[0].push(started.elapsed().as_micros());
        let started = Instant::now();
        state.withdraw(subject.case.scopes(false), &mut free)?;
        taken[1].push(started.elapsed().as_micros());
        drop(state);
        let started = Instant::now();
        let rebuilt = State::evaluate(&program, arm, subject.case.scopes(false), &mut free)?;
        taken[2].push(started.elapsed().as_micros());
        drop(rebuilt);
    }
    Ok(taken.map(|mut runs| {
        runs.sort_unstable();
        runs[RUNS / 2]
    }))
}

/// Prints what one arm did.
#[expect(clippy::print_stdout, reason = "the report is the output")]
fn print(name: &str, arm: Arm, measured: &Measured) {
    let arm = arm.name();
    let [before, after] = measured.facts;
    println!(
        "facts {name} {arm} before={before} after={after} commits={}",
        measured.commits
    );
    println!(
        "bytes {name} {arm} runs={} provenance={} waiting={}",
        measured.runs, measured.provenance, measured.waiting,
    );
    for (phase, tally) in PHASES.iter().zip(&measured.phases) {
        println!(
            "steps {name} {arm} {phase} total={} search={} logging={} beside={}",
            tally.steps(),
            tally.search,
            tally.logging,
            tally.beside,
        );
    }
    for proof in &measured.proofs {
        println!("proof {name} {arm} {proof}");
    }
}

/// Prints the steps of an attempt of the engine by charge.
#[expect(clippy::print_stdout, reason = "the report is the output")]
fn charged(name: &str, operation: &str, report: &Report) -> Spent<()> {
    let spend = report.attempt.ok_or("no attempt ran")?.spend;
    let entries = report
        .proof
        .as_ref()
        .map_or(0, entailkit::Evidence::entries);
    println!(
        "engine {name} {operation} reading={} maintenance={} search={} evidence={} checking={} proof_entries={entries}",
        spend.reading, spend.maintenance, spend.search, spend.evidence, spend.checking,
    );
    Ok(())
}

/// Runs the engine on the questions of an input and returns its own
/// explanations.
fn shipped(subject: &Subject) -> Spent<[Explanation; 2]> {
    let (case, name) = (&subject.case, subject.name.as_str());
    let [before, after] = &subject.questions;
    let kept = case.investigate(before, true)?;
    charged(name, "investigate-before", &kept)?;
    let explained_before = case.explain(before, true, None)?;
    charged(name, "explain-before", &explained_before)?;
    let held = kept.continuation.ok_or("no continuation")?;
    charged(name, "resume-withdrawn", &case.resume(before, held)?)?;
    charged(name, "investigate-after", &case.investigate(after, false)?)?;
    let explained_after = case.explain(after, false, None)?;
    charged(name, "explain-after", &explained_after)?;
    let own = |report| explained(report)?.ok_or("the engine has no proof".to_string());
    Ok([own(explained_before)?, own(explained_after)?])
}

/// Whether a candidate meets each clause on one input: its explanations,
/// the work of its evaluation and the work of its withdrawal.
fn clauses(candidate: &Measured, none: &Measured) -> [bool; 3] {
    let within =
        |phase: usize| 10 * candidate.phases[phase].steps() <= BOUND * none.phases[phase].steps();
    let accepted = candidate
        .proofs
        .iter()
        .all(|proof| proof.contains(" accepted "));
    [
        accepted && candidate.proofs.len() == 2,
        within(0),
        within(2),
    ]
}

/// Measures every arm on every input and prints the verdict.
#[expect(clippy::print_stdout, reason = "the report is the output")]
fn arms(only: Option<&str>) -> Spent<()> {
    let mut met = [[true; 3]; 2];
    let chosen = inputs().filter(|(name, ..)| only.is_none_or(|only| only == name));
    let chosen: Vec<_> = chosen.collect();
    if chosen.is_empty() {
        return Err("no such input".to_string());
    }
    for (name, (family, make), nodes) in chosen {
        let subject = Subject::new(name.clone(), family, nodes, &make(nodes))?;
        let own = shipped(&subject)?;
        let mut all = Vec::new();
        for arm in Arm::MEASURED {
            let measured = measure(&subject, arm, &own)?;
            print(&name, arm, &measured);
            let [evaluation, withdrawal, rebuild] = times(&subject, arm)?;
            println!(
                "time {name} {} evaluation={evaluation} withdrawal={withdrawal} rebuild={rebuild}",
                arm.name(),
            );
            all.push(measured);
        }
        for (met, at) in met.iter_mut().zip([2, 3]) {
            let own = clauses(&all[at], &all[0]);
            let ratio = |phase: usize| {
                let steps = |of: &Measured| of.phases[phase].steps();
                1000 * steps(&all[at]) / steps(&all[0]).max(1)
            };
            println!(
                "clause {name} {} explanations={} evaluation={} ({}/1000) withdrawal={} ({}/1000)",
                Arm::MEASURED[at].name(),
                own[0],
                own[1],
                ratio(0),
                own[2],
                ratio(2),
            );
            for (met, own) in met.iter_mut().zip(own) {
                *met &= own;
            }
        }
    }
    if only.is_none() {
        let kept = met.iter().any(|met| met.iter().all(|&met| met));
        for (met, at) in met.iter().zip([2, 3]) {
            println!("verdict {} {met:?}", Arm::MEASURED[at].name());
        }
        println!("verdict {}", if kept { "keep" } else { "refuse" });
    }
    Ok(())
}

/// Runs one arm on one input alone, or none of them, and prints the peak
/// resident memory of the process.
#[expect(clippy::print_stdout, reason = "the report is the output")]
fn memory(name: &str, arm: &str) -> Spent<()> {
    let (_, (_, make), nodes) = inputs()
        .find(|(own, ..)| own == name)
        .ok_or("no such input")?;
    let arm = if arm == "load" {
        None
    } else {
        let own = Arm::MEASURED.into_iter().find(|own| own.name() == arm);
        Some(own.ok_or("no such arm")?)
    };
    let case = Case::new(&make(nodes), &[])?;
    let program = arm.unwrap_or(Arm::None).program(&case.theory)?;
    if let Some(arm) = arm {
        let mut tally = Tally::default();
        let mut state = State::evaluate(&program, arm, case.scopes(true), &mut tally)?;
        state.withdraw(case.scopes(false), &mut tally)?;
    }
    let status = fs::read_to_string("/proc/self/status").map_err(text)?;
    let peak = status.lines().find(|line| line.starts_with("VmHWM"));
    println!(
        "memory {name} {} {}",
        arm.map_or("load", Arm::name),
        peak.ok_or("no peak")?
    );
    Ok(())
}

/// Runs the command the arguments name.
#[expect(clippy::print_stdout, reason = "the report is the output")]
fn run() -> Spent<()> {
    let given: Vec<String> = env::args().skip(1).collect();
    let given: Vec<&str> = given.iter().map(String::as_str).collect();
    // A step is one line of the stored form, which is 64 bytes.
    if lines(65) != 2 {
        return Err("another unit of work".to_string());
    }
    match given[..] {
        ["check"] => {
            for line in reference::run()? {
                println!("{line}");
            }
            Ok(())
        }
        ["arms"] => arms(None),
        ["arms", input] => arms(Some(input)),
        ["memory", input, arm] => memory(input, arm),
        _ => Err("usage: provenance-columns check | arms [INPUT] | memory INPUT ARM".to_string()),
    }
}

#[expect(clippy::print_stderr, reason = "a failure ends the program")]
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
