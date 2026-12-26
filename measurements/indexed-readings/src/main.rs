// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! One run of the study of indexed readings. The README states the
//! question, the meaning of a theory, the arms and the costs.
//!
//! `indexed-readings <file> <arm> <policy> <ceiling>` prints one JSON
//! object on a line for each requested judgment of each theory of the
//! file, one for the work of the arm on each theory and one for the
//! process. The ceiling is the steps of all attempts on one theory. With
//! the word `load` for the ceiling, the run reads and admits the file,
//! prepares nothing and asks nothing. With the word `split` after the
//! ceiling, each attempt that runs to its end is resumed once under the
//! same request, and the steps of the resumes are printed as `again` and
//! charged to no ceiling. The line of the work states the steps of every
//! attempt by the charge of the engine, with null for a charge that an
//! attempt outside an investigation does not make, and the entries of the
//! evidence that the attempts delivered. The
//! status is 0 for a run, refused theories included, and 2 for a usage,
//! source or internal error. The program knows no expected answer.

use std::collections::BTreeSet;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use entailkit::TheoryDraft;
use entailkit::{
    ClosureKey, Engine, HostGrant, Negation, ResourceEnvelope, ScopeGrant, Selection,
    Spend as Charges,
};
use withdrawal_pilot::{costs, quoted};

use crate::arms::{Arm, Found, Separate, Spend, Whole};
use crate::judge::{POLICIES, Policy, Shortcut, Tri, needs};
use crate::source::{Asked, Theory, theories};
use crate::stated::{Layout, Probe};

mod arms;
mod formula;
mod judge;
mod source;
mod stated;

/// The command line.
const USAGE: &str = "usage: indexed-readings <file> <arm> <policy> <ceiling|load> [split]";
/// The status of a usage, source or internal error.
const FAULT: u8 = 2;
/// The word that stands for the ceiling in a load run.
const LOAD: &str = "load";
/// The word that asks for a resume of each completed attempt.
const SPLIT: &str = "split";

/// The arms and the controls: the name, the layout and the shortcut. The
/// separate arm has no one layout.
const ARMS: [(&str, Option<Layout>, Shortcut); 8] = [
    ("column", Some(Layout::Column), Shortcut::None),
    ("wide", Some(Layout::Wide), Shortcut::None),
    ("partition", Some(Layout::Partition), Shortcut::None),
    ("encoded", Some(Layout::Encoded), Shortcut::None),
    ("separate", None, Shortcut::None),
    ("merged", Some(Layout::Merged), Shortcut::None),
    ("explode", Some(Layout::Column), Shortcut::Explode),
    ("decorrelate", Some(Layout::Column), Shortcut::Decorrelate),
];

/// The arm of a theory whose policy reads nothing of the engine.
#[derive(Debug)]
struct Idle(Spend);

impl Arm for Idle {
    fn probe(&mut self, _probe: &Probe, _after: bool) -> Result<Found, String> {
        Err("a probe that the policy did not plan".to_owned())
    }

    fn spend(&self) -> Spend {
        self.0
    }
}

/// What a run is made with.
#[derive(Debug, Clone, Copy)]
struct Run {
    arm: &'static str,
    layout: Option<Layout>,
    shortcut: Shortcut,
    policy: Policy,
    ceiling: u64,
    /// Whether the run reads and admits the file and asks nothing.
    load: bool,
    /// Whether each completed attempt is resumed once to split its work.
    split: bool,
}

impl Run {
    /// Reads the arguments after the file.
    fn parse(arm: &str, policy: &str, ceiling: &str, split: bool) -> Option<Self> {
        let &(arm, layout, shortcut) = ARMS.iter().find(|(name, ..)| *name == arm)?;
        Some(Self {
            arm,
            layout,
            shortcut,
            policy: *POLICIES.iter().find(|known| known.name == policy)?,
            ceiling: if ceiling == LOAD {
                0
            } else {
                ceiling.parse().ok()?
            },
            load: ceiling == LOAD,
            split,
        })
    }
}

/// The reason the engine gives for refusing default negation.
fn refusal() -> Result<String, String> {
    let engine = Engine::new(HostGrant {
        resource: ResourceEnvelope {
            source_units: u64::MAX,
            expanded_occurrences: u64::MAX,
            steps: u64::MAX,
        },
        scopes: ScopeGrant::Any,
    });
    let mut selection = Selection::signed_rules();
    selection.negation.insert(Negation::Failure);
    selection.closure.insert(ClosureKey {
        predicate: "p".into(),
        context: "ask".into(),
    });
    match engine.prepare(&TheoryDraft::new(), &selection) {
        Err(rejection) => Ok(rejection.to_string()),
        Ok(_) => Err("the engine admits default negation, which no layout states".to_owned()),
    }
}

/// The words of a list as a JSON array of strings.
fn array<'word>(words: impl Iterator<Item = &'word str>) -> String {
    let quoted: Vec<String> = words.map(quoted).collect();
    format!("[{}]", quoted.join(","))
}

/// A value of a judgment, or null where the status has none.
fn value(tri: Option<Tri>) -> String {
    tri.map_or_else(|| "null".to_owned(), |tri| quoted(tri.word()))
}

/// The members `arm`, `depends` and `bridges` that end a judgment.
fn tail(run: Run, depends: &BTreeSet<String>) -> String {
    let mut claims = Vec::new();
    let mut bridges = BTreeSet::new();
    for source in depends {
        let fields: Vec<&str> = source.split('\t').collect();
        match fields[..] {
            ["claim", reading, source, content] => {
                claims.push(array([reading, source, content].into_iter()));
            }
            ["bridge", name, ..] => {
                bridges.insert(name);
            }
            _ => {}
        }
    }
    format!(
        ",\"arm\":{},\"depends\":[{}],\"bridges\":{}}}",
        quoted(run.arm),
        claims.join(","),
        array(bridges.into_iter())
    )
}

/// The members that begin every judgment of a request.
fn head(theory: &Theory, id: &str, family: bool, asked: &Asked, policy: Policy) -> String {
    let mut line = format!(
        "{{\"theory\":{},\"id\":{}",
        quoted(&theory.name),
        quoted(id)
    );
    // Writing to a string cannot fail.
    if family {
        let family = theory.families.get(asked.place);
        let names = family.into_iter().flat_map(|family| &family.members);
        let members: Vec<_> = names
            .filter_map(|&member| theory.readings.get(member))
            .collect();
        let indexes: Vec<String> = members
            .iter()
            .map(|reading| array(reading.index.iter().map(String::as_str)))
            .collect();
        let _ = write!(
            line,
            ",\"kind\":\"family\",\"family\":{},\"members\":{},\"indexes\":[{}]",
            quoted(family.map_or("", |family| family.name.as_str())),
            array(members.iter().map(|reading| reading.name.as_str())),
            indexes.join(",")
        );
    } else if let Some(reading) = theory.readings.get(asked.place) {
        let _ = write!(
            line,
            ",\"kind\":\"reading\",\"reading\":{},\"index\":{}",
            quoted(&reading.name),
            array(reading.index.iter().map(String::as_str))
        );
    }
    let _ = write!(
        line,
        ",\"formula\":{},\"policy\":{}",
        quoted(&asked.text),
        quoted(policy.name)
    );
    line
}

/// The judgment of one request as a line.
fn judged(
    arm: &mut dyn Arm,
    theory: &Theory,
    run: Run,
    id: &str,
    family: bool,
    asked: &Asked,
    after: bool,
) -> Result<String, String> {
    let mut line = head(theory, id, family, asked, run.policy);
    let (policy, shortcut, formula) = (run.policy, run.shortcut, &asked.formula);
    let depends = if family {
        let members = theory
            .families
            .get(asked.place)
            .map(|family| &family.members);
        let members = members.ok_or("no such family")?;
        let judged = judge::family(arm, theory, policy, shortcut, members, formula, after)?;
        let _ = write!(line, ",\"status\":{}", quoted(judged.status));
        let names = [
            "universal_support",
            "universal_opposition",
            "uncontested_support",
            "uncontested_opposition",
        ];
        for (position, name) in names.into_iter().enumerate() {
            let held = judged.holds.and_then(|holds| holds.get(position).copied());
            let _ = write!(line, ",\"{name}\":{}", value(held));
        }
        judged.depends
    } else {
        let judged = judge::reading(arm, theory, policy, shortcut, asked.place, formula, after)?;
        let _ = write!(
            line,
            ",\"status\":{},\"support\":{},\"opposition\":{}",
            quoted(judged.status),
            value(judged.sides.map(|sides| sides.0)),
            value(judged.sides.map(|sides| sides.1))
        );
        judged.depends
    };
    line.push_str(&tail(run, &depends));
    Ok(line)
}

/// The requests of a theory in the order of the output: each with its
/// name, whether it is over a family and whether it follows the
/// withdrawal.
fn requests(theory: &Theory) -> Vec<(String, bool, &Asked, bool)> {
    let mut all = Vec::new();
    for after in [false, true] {
        if after && theory.withdraw.is_none() {
            break;
        }
        let suffix = if after { ".after" } else { "" };
        for (family, word, list) in [
            (false, "ask", &theory.asks),
            (true, "every", &theory.everys),
        ] {
            for (position, asked) in list.iter().enumerate() {
                all.push((
                    format!("{word}.{}{suffix}", position + 1),
                    family,
                    asked,
                    after,
                ));
            }
        }
    }
    all
}

/// The steps by charge as a JSON object. Admission, output and the stop are
/// charges that an investigation alone makes. No arm opens one, so they are
/// not counted, which null states.
fn charges(spend: &Charges) -> String {
    format!(
        "{{\"admission\":null,\"reading\":{},\"maintenance\":{},\"search\":{},\"evidence\":{},\"checking\":{},\"output\":null,\"stop\":null}}",
        spend.reading, spend.maintenance, spend.search, spend.evidence, spend.checking
    )
}

/// The lines of one admitted theory.
fn lines(theory: &Theory, run: Run, out: &mut Vec<String>) -> Result<(), String> {
    if theory.defaults {
        // No layout states default negation, and the engine names it as a
        // choice it does not evaluate.
        let reason = refusal()?;
        for (id, family, asked, _) in requests(theory) {
            let mut line = head(theory, &id, family, asked, run.policy);
            let _ = write!(
                line,
                ",\"status\":\"not-evaluated\",\"reason\":{}",
                quoted(&reason)
            );
            line.push_str(&tail(run, &BTreeSet::new()));
            out.push(line);
        }
        return Ok(());
    }
    let probes = needs(theory, run.policy, run.shortcut);
    let spend = Spend::new(run.ceiling, run.split);
    let mut arm: Box<dyn Arm + '_> = match run.layout {
        _ if probes.is_empty() => Box::new(Idle(spend)),
        Some(layout) => Box::new(Whole::new(theory, layout, &probes, spend)?),
        None => Box::new(Separate::new(theory, &probes, spend)),
    };
    for (id, family, asked, after) in requests(theory) {
        out.push(judged(
            arm.as_mut(),
            theory,
            run,
            &id,
            family,
            asked,
            after,
        )?);
    }
    let spend = arm.spend();
    out.push(format!(
        "{{\"theory\":{},\"kind\":\"spend\",\"arm\":{},\"policy\":{},\"steps\":{},\"charges\":{},\"entries\":{},\"requests\":{},\"prepares\":{},\"again\":{},\"stopped\":{}}}",
        quoted(&theory.name),
        quoted(run.arm),
        quoted(run.policy.name),
        spend.steps,
        charges(&spend.charges),
        spend.entries,
        spend.requests,
        spend.prepares,
        spend.again,
        spend.stopped
    ));
    Ok(())
}

/// Every line of a run.
fn output(path: &Path, run: Run) -> Result<Vec<String>, String> {
    let started = Instant::now();
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    let mut out = Vec::new();
    for (name, admitted) in theories(&text, stem) {
        match admitted {
            Err(reason) => out.push(format!(
                "{{\"theory\":{},\"refused\":{}}}",
                quoted(&name),
                quoted(reason)
            )),
            Ok(_) if run.load => {}
            Ok(theory) => {
                lines(&theory, run, &mut out).map_err(|error| format!("{name}: {error}"))?;
            }
        }
    }
    out.push(format!(
        "{{\"kind\":\"process\",\"arm\":{},\"policy\":{},\"ceiling\":{}{}",
        quoted(run.arm),
        quoted(run.policy.name),
        run.ceiling,
        costs(started)?
    ));
    Ok(out)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the package takes no console dependency"
)]
fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let parsed = match &arguments[..] {
        [path, arm, policy, ceiling] => {
            Run::parse(arm, policy, ceiling, false).map(|run| (Path::new(path), run))
        }
        [path, arm, policy, ceiling, split] if split == SPLIT => {
            Run::parse(arm, policy, ceiling, true).map(|run| (Path::new(path), run))
        }
        _ => None,
    };
    let result = match parsed {
        Some((path, run)) => output(path, run),
        None => Err(USAGE.to_owned()),
    };
    match result {
        Ok(out) => {
            let mut text = out.join("\n");
            text.push('\n');
            if std::io::stdout().lock().write_all(text.as_bytes()).is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(FAULT)
            }
        }
        Err(message) => {
            // Nothing can report a failure to write the message itself.
            let _ = writeln!(std::io::stderr().lock(), "indexed-readings: {message}");
            ExitCode::from(FAULT)
        }
    }
}
