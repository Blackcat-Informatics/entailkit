// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measure one checked closure under D or OWL RL in a fresh Linux process.

use std::error::Error;
use std::io::Write as _;
use std::time::Instant;

use entailkit::entailment::{Literal, Profile, Rule, Term, Triple};
use entailkit::{
    Cancellation, Completeness, Engine, Evaluation, Grounds, HostGrant, Materialized, Quantity,
    Regime, ResourceEnvelope, ScopeGrant, Stop,
};

const CAP: ResourceEnvelope = ResourceEnvelope {
    source_units: 1 << 28,
    expanded_occurrences: 1 << 28,
    steps: 1 << 28,
    joins: 1 << 26,
    facts: 1 << 22,
    term_bytes: 1 << 28,
    proof_bytes: 1 << 28,
    memory: 1 << 30,
};

fn spellings(shape: &str, count: usize) -> Result<Vec<String>, &'static str> {
    if !matches!(count, 1000 | 10_000 | 100_000) {
        return Err("use 1000, 10000 or 100000 literals");
    }
    match shape {
        "distinct" | "clash" => Ok((0..count)
            .map(|i| format!("{i:05}.0000000000000000000000"))
            .collect()),
        // Every perturbation is smaller than half a unit in the last place at 1.
        "shared" => Ok((0..count)
            .map(|i| format!("00001.00000000000000000{i:05}"))
            .collect()),
        _ => Err("use distinct, shared, owl-distinct, owl-clash or owl-shared"),
    }
}

fn triple(text: &str) -> Triple<'_> {
    Triple {
        subject: Term::Iri("urn:s"),
        predicate: "urn:p",
        object: Term::Literal(Literal {
            lexical: text,
            datatype: "http://www.w3.org/2001/XMLSchema#double",
            language: None,
            direction: None,
        }),
    }
}

fn observe(
    result: &Materialized<'_, '_>,
    text: &[String],
    classes: u64,
    clash: bool,
) -> Result<(String, String, String), Box<dyn Error>> {
    let count = text.len();
    let run = result.report.run.as_ref().ok_or("missing account")?;
    match result.report.evaluation {
        Evaluation::Completed => {
            let certificate = result.certificate.as_ref().ok_or("missing certificate")?;
            let Grounds::Closure(closure) = &certificate.grounds else {
                return Err("unexpected chase".into());
            };
            let rows: usize = closure
                .interpretation
                .tables
                .iter()
                .map(|table| table.rows.len())
                .sum();
            let boundary = result.report.datatypes.ok_or("missing datatype counts")?;
            if !matches!(result.report.completeness, Completeness::Complete { .. })
                || result.continuation.is_some()
                || boundary.admitted != count as u64
                || boundary.classes != classes
                || run.peak.of(Quantity::ProofBytes) != closure.bytes()
                || result.report.clash.map(|c| c.rule) != clash.then_some(Rule::EqDiff1)
                || result.triples.is_some() == clash
            {
                return Err(
                    format!("wrong closure for {count} inputs and {classes} classes").into(),
                );
            }
            let outcome =
                if clash {
                    if !result.report.matched.iter().any(|m| {
                        m.terms[1] == Term::Iri("http://www.w3.org/2002/07/owl#differentFrom")
                    }) {
                        return Err("no difference in the clash".into());
                    }
                    "checked eq-diff1"
                } else {
                    validate_output(result, text, rows)?;
                    "complete"
                };
            Ok((
                outcome.into(),
                rows.to_string(),
                closure.bytes().to_string(),
            ))
        }
        Evaluation::Stopped(reason) => {
            let halted = result.report.unfinished.ok_or("missing stop phase")?;
            if result.triples.is_some()
                || result.certificate.is_some()
                || result.continuation.is_none()
                || result.report.completeness != Completeness::Incomplete
                || halted.stop != reason
            {
                return Err("expected an incomplete stop with a continuation".into());
            }
            Ok((
                format!("unqualified {:?} {reason}", halted.charge),
                "-".into(),
                "-".into(),
            ))
        }
        ref other => Err(format!(
            "unexpected evaluation {other:?}, input {:?}",
            result.report.input
        )
        .into()),
    }
}

fn validate_output(
    result: &Materialized<'_, '_>,
    text: &[String],
    rows: usize,
) -> Result<(), Box<dyn Error>> {
    let triples = result.triples.as_ref().ok_or("missing output")?;
    let count = text.len();
    let mut expected: std::collections::BTreeSet<_> = text.iter().map(String::as_str).collect();
    for row in triples.iter().filter(|row| row.predicate == "urn:p") {
        let Term::Literal(literal) = row.object else {
            return Err("a literal became a resource".into());
        };
        if !expected.remove(literal.lexical) || row != triple(literal.lexical) {
            return Err("changed or repeated input triple".into());
        }
    }
    if !expected.is_empty() {
        return Err("missing input".into());
    }
    if result.report.profile == Profile::D
        && (rows != 7 * count + 32 || triples.len() != count + 32)
    {
        return Err("wrong D closure size".into());
    }
    Ok(())
}

fn peak_kib() -> Result<u64, Box<dyn Error>> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let peak = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .ok_or("missing VmHWM")?;
    Ok(peak
        .trim()
        .strip_suffix(" kB")
        .ok_or("unexpected VmHWM unit")?
        .parse()?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let shape = args.next().ok_or("missing family")?;
    let count: usize = args.next().ok_or("missing literal count")?.parse()?;
    let peak = args.next().map(|arg| arg.parse::<u64>()).transpose()?;
    if peak.is_some_and(|bytes| bytes == 0 || bytes > CAP.memory) || args.next().is_some() {
        return Err("supply at most one measured peak from 1 to 1073741824 bytes".into());
    }
    let memory = peak.map_or(CAP.memory, |bytes| bytes - 1);
    let resource = ResourceEnvelope { memory, ..CAP };
    let (profile, family) = match shape.strip_prefix("owl-") {
        Some(family) => (Profile::OwlRl, family),
        None if shape != "clash" => (Profile::D, shape.as_str()),
        None => return Err("use owl-clash for the functional property".into()),
    };
    let text = spellings(family, count)?;
    let mut graph: Vec<_> = text.iter().map(|s| triple(s)).collect();
    let clash = family == "clash";
    if clash {
        graph[0].predicate = "urn:functional";
        graph[1].predicate = "urn:functional";
        graph.push(Triple {
            subject: Term::Iri("urn:functional"),
            predicate: "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
            object: Term::Iri("http://www.w3.org/2002/07/owl#FunctionalProperty"),
        });
    }
    let regime = Regime { profile, resource };
    let engine = Engine::new(HostGrant {
        resource,
        scopes: ScopeGrant::Any,
    });
    let cancellation = Cancellation::new();
    let start = Instant::now();
    let result = engine.materialize(&graph, &regime, &cancellation);
    let ns = start.elapsed().as_nanos();
    let rss = peak_kib()?;
    if let Some(expected) = peak
        && !matches!(
            result.report.evaluation,
            Evaluation::Stopped(stop @ Stop::BudgetExhausted(bound))
                if stop.quantity() == Some(Quantity::Memory)
                    && bound.limit == memory && bound.observed == expected
        )
    {
        return Err(format!("expected a memory stop requesting {expected} bytes").into());
    }
    let classes = if family == "shared" { 1 } else { count as u64 };
    let (outcome, rows, proof) = observe(&result, &text, classes, clash)?;
    let run = result.report.run.as_ref().ok_or("missing account")?;
    let spend = run.spend;
    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement binary owns its output stream"
    )]
    let mut output = std::io::stdout().lock();
    writeln!(
        output,
        "{shape}\t{count}\t{memory}\t{outcome}\t{rows}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{proof}\t{}\t{rss}\t{ns}",
        spend.reading,
        spend.search,
        spend.evidence,
        spend.checking,
        spend.output,
        spend.total(),
        run.peak.of(Quantity::Facts),
        run.peak.of(Quantity::Memory)
    )?;
    Ok(())
}
