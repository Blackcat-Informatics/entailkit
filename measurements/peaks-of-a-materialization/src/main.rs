// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Compare cold and resumed materialization peaks with two final stores.

use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::time::Instant;

use entailkit::entailment::{Profile, Triple};
use entailkit::{
    Cancellation, Charge, Completeness, Engine, Evaluation, HostGrant, MaterializationContinuation,
    Materialized, Quantity, Regime, ResourceEnvelope, Run, ScopeGrant, Stop, Unfinished,
};

mod delivery;
mod graph;
mod stores;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [profile, size, cap] = args.as_slice() else {
        return Err("usage: peaks-of-a-materialization rdf|rdfs|owl-rl size bytes".into());
    };
    let profile = match profile.as_str() {
        "rdf" => Profile::Rdf,
        "rdfs" => Profile::Rdfs,
        "owl-rl" => Profile::OwlRl,
        _ => return Err("expected rdf, rdfs or owl-rl".into()),
    };
    let size = size.parse()?;
    if profile != Profile::OwlRl && !matches!(size, 32 | 256 | 2048) {
        return Err("expected 32, 256 or 2048 instances".into());
    }
    let memory = cap.parse()?;
    let resource = ResourceEnvelope {
        memory,
        ..ResourceEnvelope::UNBOUNDED
    };
    let names;
    let company;
    let graph = if profile == Profile::OwlRl {
        company = graph::Enterprise::new(size)?;
        let graph = company.graph()?;
        if graph.len() != size {
            return Err("wrong number of enterprise triples".into());
        }
        graph
    } else {
        names = graph::Names::new(size);
        names.graph()?
    };
    let result = measure(&graph, Regime { profile, resource })?;
    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement binary owns its output stream"
    )]
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{profile:?} n={size} input={} cap={memory} {result} rss_kib={}",
        graph.len(),
        resident()?
    )?;
    Ok(())
}

/// Read the process high water mark once, after the runs, replay and probes.
fn resident() -> Result<u64> {
    let status = fs::read_to_string("/proc/self/status")?;
    let field = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .ok_or("missing VmHWM in /proc/self/status")?;
    let number = field
        .trim()
        .strip_suffix(" kB")
        .ok_or("unexpected VmHWM unit")?;
    Ok(number.trim().parse()?)
}

fn refusal(done: &Materialized<'_, '_>, stage: &str) -> Result<Option<String>> {
    if let Evaluation::Stopped(stop @ Stop::BudgetExhausted(bound)) = done.report.evaluation
        && stop.quantity() == Some(Quantity::Memory)
    {
        if done.triples.is_some()
            || done.certificate.is_some()
            || done.continuation.is_none()
            || done.report.completeness != Completeness::Incomplete
        {
            return Err("memory stop must be incomplete with only a continuation".into());
        }
        let unfinished = done
            .report
            .unfinished
            .ok_or("missing phase of memory stop")?;
        if unfinished.stop != stop {
            return Err("inconsistent reasons for a memory stop".into());
        }
        let charge = unfinished.charge;
        let mut label = format!("unqualified {stage} {charge:?} {bound}");
        if done.report.profile == Profile::OwlRl {
            use std::fmt::Write as _;
            let run = done.report.run.ok_or("missing stopped account")?;
            write!(
                label,
                " peak={} facts={} work={}",
                run.peak.of(Quantity::Memory),
                run.peak.of(Quantity::Facts),
                costs(&run),
            )?;
        }
        return Ok(Some(label));
    }
    Ok(None)
}

fn complete(done: &Materialized<'_, '_>) -> Result<Run> {
    let report = &done.report;
    if report.evaluation != Evaluation::Completed
        || !matches!(report.completeness, Completeness::Complete { .. })
        || done.certificate.is_none()
        || report.closure.is_none()
        || done.continuation.is_some()
    {
        return Err(format!("expected a checked closure, got {report:?}").into());
    }
    report.run.ok_or_else(|| "missing completed run".into())
}

/// The comparison uses exact integers. Round only the displayed quotient.
fn comparison(peak: u64, store: u64) -> String {
    let (peak, store) = (u128::from(peak), u128::from(store));
    let verdict = if 2 * peak <= 3 * store {
        "within"
    } else {
        "over"
    };
    format!("{}({verdict})", quotient(peak, store))
}

fn quotient(peak: u128, store: u128) -> String {
    let ratio = (100 * peak + store / 2) / store;
    format!("{}.{:02}", ratio / 100, ratio % 100)
}

/// Check that the interruption falls between the last search step and evidence.
fn boundary(stopped: &Materialized<'_, '_>, first: &Run, steps: u64) -> Result<(Run, Stop)> {
    let Some(Unfinished {
        stop: stop @ Stop::BudgetExhausted(bound),
        charge: Charge::Evidence,
    }) = stopped.report.unfinished
    else {
        return Err(format!("expected a stop in evidence, got {:?}", stopped.report).into());
    };
    let prefix = stopped.report.run.ok_or("missing interrupted run")?;

    if stopped.report.evaluation != Evaluation::Stopped(stop)
        || bound.name != "steps"
        || bound.limit != steps
        || prefix.spend.total() != steps
        || prefix.spend.reading != first.spend.reading
        || prefix.spend.search != first.spend.search
        || prefix.peak.of(Quantity::Facts) != first.peak.of(Quantity::Facts)
        || prefix.snapshot != first.snapshot
        || stopped.report.completeness != Completeness::Incomplete
        || stopped.triples.is_some()
        || stopped.certificate.is_some()
    {
        return Err("run did not stop with all facts before evidence".into());
    }
    Ok((prefix, stop))
}

/// Find the first phase that requests the measured peak. This extra run
/// uses a smaller grant and contributes no bytes to the comparison.
fn locate<'g, 'a>(
    graph: &'g [Triple<'a>],
    mut regime: Regime,
    peak: u64,
    continuation: Option<MaterializationContinuation<'g, 'a>>,
) -> Result<Charge> {
    let limit = peak.checked_sub(1).ok_or("missing memory peak")?;
    regime.resource.memory = limit;
    let engine = Engine::new(HostGrant {
        resource: regime.resource,
        scopes: ScopeGrant::Any,
    });
    let cancel = Cancellation::new();
    let done = match continuation {
        None => engine.materialize(graph, &regime, &cancel),
        Some(held) => engine.resume_materialization(graph, &regime, held, &cancel),
    };
    let Some(Unfinished {
        stop: Stop::BudgetExhausted(bound),
        charge,
    }) = done.report.unfinished
    else {
        return Err("expected exhaustion one byte below the peak".into());
    };
    if refusal(&done, "probe")?.is_none() || bound.limit != limit || bound.observed != peak {
        return Err(format!("expected a memory request for {peak}, got {bound}").into());
    }
    Ok(charge)
}

fn costs(run: &Run) -> String {
    let spent = run.spend;
    let bytes = run.peak.of(Quantity::ProofBytes);
    format!(
        "{}/{}/{}/{}/{}/{bytes}",
        spent.reading, spent.search, spent.evidence, spent.checking, spent.output
    )
}

fn measure(graph: &[Triple<'_>], regime: Regime) -> Result<String> {
    let engine = Engine::new(HostGrant {
        resource: regime.resource,
        scopes: ScopeGrant::Any,
    });
    let cancel = Cancellation::new();
    let start = Instant::now();
    let cold = engine.materialize(graph, &regime, &cancel);
    let cold_ns = start.elapsed().as_nanos();
    if let Some(result) = refusal(&cold, "cold")? {
        return Ok(format!("{result} cold_ns={cold_ns}"));
    }
    let first = complete(&cold)?;
    let triples = cold.triples.as_ref().ok_or("missing cold triples")?;
    drop(cold.certificate);

    let steps = first.spend.reading + first.spend.search;
    let limited = Regime {
        resource: ResourceEnvelope {
            steps,
            ..regime.resource
        },
        ..regime
    };
    let stopped = engine.materialize(graph, &limited, &cancel);
    if let Some(result) = refusal(&stopped, "prefix")? {
        return Ok(format!("{result} cold_ns={cold_ns}"));
    }
    let (prefix, stop) = boundary(&stopped, &first, steps)?;
    let facts = first.peak.of(Quantity::Facts);
    let continuation = stopped.continuation.ok_or("missing continuation")?;
    let warm = engine.resume_materialization(graph, &regime, continuation, &cancel);
    if let Some(result) = refusal(&warm, "warm")? {
        return Ok(format!("{result} cold_ns={cold_ns}"));
    }
    let last = complete(&warm)?;
    if warm.triples != cold.triples
        || warm.report.tally != cold.report.tally
        || warm.report.closure != cold.report.closure
        || first.snapshot != last.snapshot
        || last.carried.steps != steps
        || last.peak.of(Quantity::Facts) != facts
        || last.spend.search != 0
    {
        return Err("resumed run differs from cold or repeated search".into());
    }
    drop(warm);
    let (search, state) = stores::search(graph, regime, &prefix, stop)?;
    let closure = cold.report.closure.ok_or("missing closure identity")?;
    let delivery = delivery::delivery(graph, regime, &first, closure)?;
    let (rows, text) = stores::rows(triples)?;
    if rows == 0 || state == 0 {
        return Err("expected nonempty stores".into());
    }
    let peak = |run: &Run| run.peak.of(Quantity::Memory);
    let cold_phase = locate(graph, regime, peak(&first), None)?;
    let repeated = engine.materialize(graph, &limited, &cancel);
    boundary(&repeated, &first, steps)?;
    let held = repeated.continuation.ok_or("missing probe continuation")?;
    let warm_phase = locate(graph, regime, peak(&last), Some(held))?;
    let with_text = |run: &Run| quotient(peak(run).into(), u128::from(rows) + u128::from(text));
    let ratios = |run: &Run| {
        format!(
            "{}/{}",
            comparison(peak(run), rows),
            comparison(peak(run), state)
        )
    };
    Ok(format!(
        "output={} facts={facts} rows={rows} state={state} search={search} prefix={} cold={} warm={} cold_ratios={} warm_ratios={} cold_work={} warm_work={} cold_phase={cold_phase:?} warm_phase={warm_phase:?} {delivery} text={text} cold_with_text={} warm_with_text={} cold_ns={cold_ns}",
        triples.len(),
        peak(&prefix),
        peak(&first),
        peak(&last),
        ratios(&first),
        ratios(&last),
        costs(&first),
        costs(&last),
        with_text(&first),
        with_text(&last)
    ))
}
