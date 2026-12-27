// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Standalone release comparator for the IRI-only subclass and type projection.

use std::fmt::Write as _;
use std::io::Write as _;
use std::time::Instant;

use purrdf_core::RdfDatasetBuilder;
use purrdf_entail::{Materialization, materialize};
use thin_rust_alloc_probe::{CountingAllocator, WholeProcessWindow};

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

fn main() -> Result<(), String> {
    let path = std::env::args().nth(1).ok_or("expected input file")?;
    let input = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let window = WholeProcessWindow::open();
    let start = Instant::now();
    let mut builder = RdfDatasetBuilder::new();
    for line in input.lines() {
        let mut parts = line.split_whitespace();
        let mut next = || {
            builder
                .intern_iri(parts.next().ok_or("expected IRI")?)
                .map_err(|error| error.to_string())
        };
        let row = (next()?, next()?, next()?);
        if parts.next().is_some() {
            return Err(format!("extra term in {line}"));
        }
        builder
            .push_quad(row.0, row.1, row.2, None)
            .map_err(|error| error.to_string())?;
    }
    let graph = builder.freeze().map_err(|error| error.to_string())?;
    let translation = start.elapsed().as_nanos();
    let (closure, _) =
        materialize(graph.as_ref(), Materialization::Rdfs).map_err(|error| error.to_string())?;
    let mut rows = String::new();
    for quad in closure.quads() {
        let s = closure.term_value(quad.s);
        let o = closure.term_value(quad.o);
        if let (Some(s), Some(o)) = (s.as_iri(), o.as_iri()) {
            if s.starts_with("urn:") && o.starts_with("urn:") && s != o {
                let p = closure.term_value(quad.p);
                writeln!(rows, "{s} {} {o}", p.as_iri().ok_or("non-IRI predicate")?)
                    .map_err(|error| error.to_string())?;
            }
        }
    }
    let elapsed = start.elapsed().as_nanos();
    let counts = window.close();
    writeln!(
        std::io::stdout(),
        "{translation} {elapsed} {} {}\n{rows}",
        counts.allocations,
        counts.peak_working_bytes
    )
    .map_err(|error| error.to_string())
}
