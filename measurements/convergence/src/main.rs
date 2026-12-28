// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A projected empty delta against internal convergence after signed edits.

mod attempts;
mod native;
mod trace;

use native::{Native, Stream};
use std::io::{self, Write};
use trace::{State, TRACE, View, rebuild};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const CAP: u64 = 1 << 22;

fn main() -> Result<()> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement binary owns its output stream"
    )]
    let mut out = io::stdout().lock();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let extra = args.first().is_some_and(|s| s == "--resume");
    let [shape, size] = &args[usize::from(extra)..] else {
        return Err("usage: convergence [--resume] path|cycle 3|8|32".into());
    };
    let n: usize = size.parse()?;
    if !matches!(shape.as_str(), "path" | "cycle") || !matches!(n, 3 | 8 | 32) {
        return Err("outside the registered graphs".into());
    }
    let mut edges: Vec<_> = (1..n).map(|i| (i - 1, i)).collect();
    if shape == "cycle" {
        edges.push((n - 1, 0));
    }
    writeln!(
        out,
        "graph {shape}-{n} edges={} reached_bytes={} pending_bytes={}",
        edges.len(),
        size_of::<u64>(),
        size_of::<u64>()
    )?;
    if !extra && shape == "path" && n == 3 {
        trace::minimize(&mut out)?;
    }
    let case = Native::new(n, &edges)?;
    writeln!(out, "snapshot {}", case.theory.snapshot())?;
    let mut stream = Stream::new();
    let mut state = State::default();
    let view = View::admit(0, 1)?;
    let mut answers = Vec::new();
    for edit in TRACE {
        let expected = rebuild(n, &edges, edit.seed);
        if !extra {
            state.compare(&mut out, &edges, n - 1, edit, expected, &view)?;
        }
        answers.push(stream.settle(&mut out, &case, &edges, edit, expected, &view)?);
    }
    if extra {
        return attempts::supplement(&mut out, &case, &answers, n, shape == "cycle");
    }
    attempts::grid(&mut out, &case, answers[1])?;
    attempts::schedule(&mut out, &case, false, &answers)?;
    attempts::schedule(&mut out, &case, true, &answers)?;
    // Withhold all update records until both public schedules agree.
    for (edit, signed) in TRACE.into_iter().zip(answers) {
        writeln!(
            out,
            "settled edit={} seed={} opposition={} block={} reach={} visible={}",
            edit.name,
            edit.seed,
            edit.oppose,
            edit.block,
            signed.label(),
            view.apply(signed, edit.block).label()
        )?;
    }
    let process = std::fs::read_to_string("/proc/self/status")?;
    let peak = process
        .lines()
        .find_map(|s| s.strip_prefix("VmHWM:"))
        .and_then(|s| s.trim().strip_suffix(" kB"))
        .ok_or("missing VmHWM in KiB")?
        .trim()
        .parse::<usize>()?;
    writeln!(out, "peak process_bytes={}", peak * 1024)?;
    Ok(())
}
