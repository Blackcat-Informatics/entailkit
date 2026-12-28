// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Cold comparison of physical joins under one checked evidence contract.

mod batch;
mod cases;
mod join;
mod oracle;
mod trie;

use cases::Case;
use join::{Plan, Stats};
use std::hint::black_box;
use std::io::{self, Write};
use std::path::Path;
use std::time::Instant;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement binary owns its output stream"
    )]
    let mut out = io::stdout().lock();
    let mut args = std::env::args().skip(1);
    let mode = args.next().ok_or("expected a mode")?;
    if mode == "controls" {
        oracle::controls()?;
        writeln!(
            out,
            "8320 tiny inputs, both snapshots, six executions each and corruption controls passed"
        )?;
        return Ok(());
    }
    let name = args.next().ok_or("expected a source")?;
    let case = Case::new(&name)?;
    let path = args.next().ok_or("expected the reference directory")?;
    let paths = ["before", "after"].map(|phase| Path::new(&path).join(phase));
    if mode == "oracle" {
        for (i, file) in paths.iter().enumerate() {
            std::fs::write(file, oracle::encode(&oracle::enumerate(&case, i == 1)))?;
        }
        return Ok(());
    }
    let expected = [std::fs::read(&paths[0])?, std::fs::read(&paths[1])?];
    black_box((&case, &expected));
    let count: usize = args.next().ok_or("expected a repeat count")?.parse()?;
    let mut stats = Stats::default();
    let mut counts = [0; 2];
    let started = Instant::now();
    match mode.as_str() {
        "load" => (),
        "choice" => {
            for _ in 0..count {
                black_box(Plan::choose(black_box(&case)));
                black_box(Plan::choose(black_box(&case)));
            }
        }
        _ => {
            let plan = match mode.as_str() {
                "batch" => Plan::Batch,
                "forward" => Plan::Forward,
                "reverse" => Plan::Reverse,
                "delayed" => Plan::Delayed,
                "trie" => Plan::Trie,
                "selector" => Plan::Selector,
                _ => return Err("unknown plan".into()),
            };
            for _ in 0..count {
                for i in 0..2 {
                    let proofs = join::run(black_box(&case), plan, i == 1, &mut stats)?;
                    counts[i] = proofs.len();
                    if !oracle::checked(&case, i == 1, &proofs, &expected[i]) {
                        return Err(format!(
                            "invalid table or derivation for {name} at snapshot {i}"
                        )
                        .into());
                    }
                }
            }
        }
    }
    let elapsed = started.elapsed().as_nanos();
    let process = std::fs::read_to_string("/proc/self/status")?;
    let peak = process
        .lines()
        .find_map(|s| s.strip_prefix("VmHWM:"))
        .and_then(|value| value.split_whitespace().next())
        .ok_or("missing resident high water mark")?
        .parse::<usize>()?
        * 1024;
    writeln!(
        out,
        "{} {} {} {} {} {elapsed} {peak}",
        counts[0], counts[1], stats.partial, stats.payload, stats.index
    )?;
    Ok(())
}
