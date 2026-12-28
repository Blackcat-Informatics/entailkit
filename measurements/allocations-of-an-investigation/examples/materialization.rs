// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Compare the account of a cold and a resumed RDFS closure with allocation
//! windows. The package README defines the two different measures.

use std::error::Error;
use std::io::{self, Write};

use entailkit::entailment::{Profile, Term, Triple};
use entailkit::{
    Cancellation, Charge, Engine, Evaluation, HostGrant, Materialized, Quantity, Regime,
    ResourceEnvelope, Run, ScopeGrant, Stop, StratumStatus,
};
use thin_rust_alloc_probe::{CountingAllocator, WholeProcessWindow};

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn complete(result: &Materialized<'_, '_>) -> Result<Run> {
    if result.report.evaluation != Evaluation::Completed
        || result.stratum_status() != Some(StratumStatus::Complete)
        || result.triples.is_none()
        || result.report.closure.is_none()
        || result.continuation.is_some()
    {
        return Err(format!("expected a checked closure, got {:?}", result.report).into());
    }
    result.report.run.ok_or_else(|| "missing account".into())
}

fn graph() -> [Triple<'static>; 3] {
    let subclass = "http://www.w3.org/2000/01/rdf-schema#subClassOf";
    let member = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
    let row = |s, predicate, o| Triple {
        subject: Term::Iri(s),
        predicate,
        object: Term::Iri(o),
    };
    [
        row("urn:a", member, "urn:C"),
        row("urn:C", subclass, "urn:D"),
        row("urn:D", subclass, "urn:E"),
    ]
}

fn main() -> Result<()> {
    let graph = graph();
    let resource = ResourceEnvelope {
        memory: 1 << 24,
        ..ResourceEnvelope::UNBOUNDED
    };
    let engine = Engine::new(HostGrant {
        resource,
        scopes: ScopeGrant::Any,
    });
    let regime = Regime {
        profile: Profile::Rdfs,
        resource,
    };
    let cancel = Cancellation::new();
    let window = WholeProcessWindow::open();
    let (cold, cold_count) = window.metered(|| engine.materialize(&graph, &regime, &cancel));
    let total = window.close();
    if cold_count.allocations != total.allocations
        || cold_count.requested_bytes != total.requested_bytes
    {
        return Err("unexpected allocation in the cold window".into());
    }
    let first = complete(&cold)?;
    let steps = first.spend.reading + first.spend.search;
    let limited = Regime {
        resource: ResourceEnvelope { steps, ..resource },
        ..regime
    };

    let window = WholeProcessWindow::open();
    let (prefix, part_count) = window.metered(|| engine.materialize(&graph, &limited, &cancel));
    let end = prefix.report.unfinished.ok_or("missing stop")?;
    if !matches!(end.stop, Stop::BudgetExhausted(bound) if bound.name == "steps")
        || end.charge != Charge::Evidence
        || prefix.stratum_status() != Some(StratumStatus::LowerBound)
        || prefix.triples.is_some()
    {
        return Err("expected a step stop before evidence".into());
    }
    let part = prefix.report.run.ok_or("missing prefix account")?;
    let held = prefix.continuation.ok_or("missing continuation")?;
    let (warm, warm_count) =
        window.metered(|| engine.resume_materialization(&graph, &regime, held, &cancel));
    let chain = window.close();
    if part_count.allocations + warm_count.allocations != chain.allocations
        || part_count.requested_bytes + warm_count.requested_bytes != chain.requested_bytes
    {
        return Err("unexpected allocation between the two calls".into());
    }
    let last = complete(&warm)?;
    if warm.triples != cold.triples
        || warm.report.closure != cold.report.closure
        || warm.report.tally != cold.report.tally
        || first.snapshot != last.snapshot
        || last.carried.steps != steps
        || last.spend.search != 0
    {
        return Err("the resumed run differs from the cold closure or repeats search".into());
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement owns its output stream"
    )]
    let mut out = io::stdout().lock();
    for (name, run, count) in [
        ("cold", first, cold_count),
        ("prefix", part, part_count),
        ("resume", last, warm_count),
    ] {
        writeln!(
            out,
            "{name} steps={} ledger_peak={} {count}",
            run.spend.total(),
            run.peak.of(Quantity::Memory)
        )?;
    }
    writeln!(out, "prefix and resume {chain}")?;
    Ok(())
}
