// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Compare two admitted source indexes under signed investigations.

mod native;
mod session;
mod source;

use native::Native;
use session::{Point, Session};
use source::{Admission, Graph, Policy};
use std::{
    io::{self, Write},
    time::Instant,
};
use thin_rust_alloc_probe::{CountingAllocator, CurrentThreadWindow};

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;
const CAP: u64 = 1 << 23;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// Drop the actual object in isolation. Include its inline value in
// addition to all released heap storage, including spare capacity.
fn owned<T>(window: &CurrentThreadWindow, value: T) -> Result<usize> {
    let before = window.sample();
    drop(value);
    let after = window.sample();
    assert_eq!(after.allocations, before.allocations);
    Ok(size_of::<T>() + usize::try_from(before.retained_bytes - after.retained_bytes)?)
}

fn footprint(out: &mut impl Write, grant: Admission) -> Result<usize> {
    let window = CurrentThreadWindow::open();
    let (live, index, held) = {
        let native = Native::prepare(grant)?;
        let mut session = Session::new(&native, grant)?;
        let (_, proof) = session.insertions()?;
        let live = window.sample().retained_bytes;
        drop(proof);
        let held = owned(&window, session.continuation()?)?;
        let index = owned(&window, session.index)?;
        (live, index, held)
    };
    assert_eq!(window.close().retained_bytes, 0);
    let combined = index + held;
    writeln!(
        out,
        "footprint policy={:?} live_heap={live} index={index} continuation={held} combined={combined}",
        grant.policy
    )?;
    Ok(combined)
}

fn trace(grant: Admission, window: &CurrentThreadWindow) -> Result<([Point; 7], i64)> {
    let (prefix, correction, old, proof, live) = {
        let native = Native::prepare(grant)?;
        let mut session = Session::new(&native, grant)?;
        let (prefix, proof) = session.insertions()?;
        let live = window.sample().retained_bytes;
        let correction = session.correction(&proof)?;
        (prefix, correction, session.continuation()?, proof, live)
    };
    // Revoke access even when a declaration forbids deleting the record.
    // Read the remaining authorized sources into a new preparation.
    let restricted = Admission {
        revoked: true,
        ..grant
    };
    let native = Native::prepare(restricted)?;
    let mut session = Session::new(&native, restricted)?;
    let [revoked, retract] = session.restricted(old, &proof)?;
    let [left, seed, right, both] = prefix;
    Ok((
        [left, seed, right, both, correction, revoked, retract],
        live,
    ))
}

fn measure(out: &mut impl Write, grant: Admission, pair: usize) -> Result<()> {
    let started = Instant::now();
    let window = CurrentThreadWindow::open();
    let (points, live) = trace(grant, &window)?;
    let memory = window.close();
    let ns = started.elapsed().as_nanos();
    assert_eq!(memory.retained_bytes, 0);
    let steps = points[4].public.total() + points[6].public.total();
    let exact = points[4].closure.total() + points[6].closure.total();
    assert!(steps <= 2 * CAP && exact <= 2 * CAP);
    writeln!(
        out,
        "run policy={:?} pair={pair} public={steps} closure={exact} allocations={} requested={} live_heap={live} peak_heap={} ns={ns}",
        grant.policy, memory.allocations, memory.requested_bytes, memory.peak_working_bytes
    )?;
    for point in points {
        let p = point.public;
        let c = point.closure;
        writeln!(
            out,
            "settled edit={:?} answer={:?} snapshot={} public={} admission={} read={} maintain={} search={} log={} check={} output={} stop={} entries={} closure={} closure_log={} closure_check={}",
            point.state,
            point.answer,
            point.snapshot,
            p.total(),
            p.admission,
            p.reading,
            p.maintenance,
            p.search,
            p.evidence,
            p.checking,
            p.output,
            p.stop,
            point.entries,
            c.total(),
            c.evidence,
            c.checking
        )?;
    }
    Ok(())
}

fn main() -> Result<()> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement binary owns its output stream"
    )]
    let mut out = io::stdout().lock();
    for n in [8, 32, 128] {
        for cycle in [false, true] {
            let graph = Graph { n, cycle };
            let shape = if cycle { "cycle" } else { "path" };
            writeln!(out, "graph {shape}-{n}")?;
            source::controls(graph)?;
            let mutable = Admission {
                graph,
                policy: Policy::Mutable,
                revoked: false,
            };
            let declared = Admission {
                policy: Policy::Declared,
                ..mutable
            };
            let baseline = footprint(&mut out, mutable)?;
            let candidate = footprint(&mut out, declared)?;
            writeln!(out, "bound met={}", 10 * candidate <= 7 * baseline)?;
            for (i, order) in [
                [mutable, declared],
                [declared, mutable],
                [mutable, declared],
            ]
            .into_iter()
            .enumerate()
            {
                for grant in order {
                    measure(&mut out, grant, i)?;
                }
            }
        }
    }
    Ok(())
}
