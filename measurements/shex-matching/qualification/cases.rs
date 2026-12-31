// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The cost of a call of the donor on the families of the measurement, and
//! the agreement of both validators on each.

use std::fmt::Write as _;
use std::hint::black_box;
use std::time::Instant;

use entailkit_rdf::Term;
use entailkit_shex as ek;
use purrdf_rdf::{TermValue, parse_dataset};
use purrdf_shex as donor;
use thin_rust_alloc_probe::{CurrentThreadWindow, Measurement};

use crate::{convert, unbounded};

type Made<T> = Result<T, String>;

/// One input: a schema, a graph and the nodes to check against the shape `s`.
struct Case {
    family: &'static str,
    size: usize,
    schema: String,
    data: String,
    nodes: Vec<String>,
}

/// The calls that one time is the mean of.
const CALLS: usize = 16;

fn case(family: &'static str, size: usize) -> Case {
    let prefix = "PREFIX : <urn:>\n";
    let mut schema = prefix.to_owned();
    let mut data = prefix.to_owned();
    let mut nodes = vec!["urn:n0".to_owned()];
    match family {
        // Each expression includes the one before it twice.
        "inclusions" => {
            schema += ":t { $:t0 (:p . ?; :q . ?) }\n";
            for at in 1..=size {
                let _ = writeln!(schema, ":t{at}s {{ $:t{at} (&:t{0}; &:t{0}) }}", at - 1);
            }
            let _ = writeln!(schema, ":s {{ &:t{size} }}");
            data += ":n0 :p 1, 2 ; :q 3 .\n";
        }
        // As many constraints on one predicate as triples, each of which
        // admits the values from its own place on.
        "choices" => {
            let each = (0..size).map(|from| {
                let values: Vec<String> = (from..size).map(|value| value.to_string()).collect();
                format!(":p [{}]", values.join(" "))
            });
            let _ = writeln!(schema, ":s {{ {} }}", each.collect::<Vec<_>>().join("; "));
            let values: Vec<String> = (0..size).map(|value| value.to_string()).collect();
            let _ = writeln!(data, ":n0 :p {} .", values.join(", "));
        }
        "incoming" => {
            schema += ":s { ^:p IRI + }\n";
            for at in 0..size {
                let _ = writeln!(data, ":m{at} :p :n0 .");
            }
        }
        "chain" => {
            schema += ":s { :p @:s * }\n";
            for at in 0..size {
                let _ = writeln!(data, ":n{at} :p :n{} .", at + 1);
            }
        }
        // Each node leads to every node.
        "dense" => {
            schema += ":s { :p @:s * }\n";
            for from in 0..size {
                for to in 0..size {
                    let _ = writeln!(data, ":n{from} :p :n{to} .");
                }
            }
        }
        // Records of one shape, each checked once.
        _ => {
            schema +=
                ":s { a [:T] ; :name LITERAL ; :age MININCLUSIVE 0 ? ; (:mail . | :tel .) + }\n";
            for at in 0..size {
                let _ = writeln!(
                    data,
                    ":n{at} a :T ; :name \"x\" ; :age {at} ; :mail :a ; :tel 5 ."
                );
            }
            nodes = (0..size).map(|at| format!("urn:n{at}")).collect();
        }
    }
    Case {
        family,
        size,
        schema,
        data,
        nodes,
    }
}

fn measured<T>(run: impl FnOnce() -> T) -> (T, Measurement) {
    let window = CurrentThreadWindow::open();
    let result = run();
    (result, window.close())
}

/// The nanoseconds of each call, over the calls.
fn timed(mut run: impl FnMut()) -> u128 {
    let start = Instant::now();
    for _ in 0..CALLS {
        run();
    }
    start.elapsed().as_nanos() / CALLS as u128
}

fn line(case: &Case) -> Made<String> {
    let base = Some("urn:");
    let parsed = donor::parse_shexc(&case.schema, base).map_err(|error| error.to_string())?;
    let data = parse_dataset(case.data.as_bytes(), "text/turtle", base);
    let data = data.map_err(|error| error.to_string())?;
    let schema = convert::schema(&parsed, &[])?;
    let rows = convert::rows(&data);
    let triples = convert::triples(&rows)?;
    let graph = ek::Graph::read(&triples, &mut unbounded());
    let graph = graph.map_err(|stop| format!("{stop:?}"))?;
    let map = case.nodes.iter();
    let map: Vec<_> = map
        .map(|node| (Term::Iri(node), ek::Selector::Shape("urn:s")))
        .collect();

    let plan = ek::Request::default().admit(&schema, &mut unbounded());
    let plan = plan.map_err(|refusal| format!("{refusal:?}"))?;
    let report = plan.validate(&graph, &map, &mut ek::Inert, &mut unbounded());
    let report = report.map_err(|fault| format!("{fault:?}"))?;
    let nodes = case.nodes.iter();
    let selector = || donor::ShapeSelector::Label("urn:s".to_owned());
    let map: Vec<_> = nodes
        .map(|node| (TermValue::iri(node), selector()))
        .collect();
    let options = donor::ValidationOptions::default();
    let (theirs, run) = measured(|| donor::validate_with(&parsed, &data, &map, &options));
    let theirs = theirs.map_err(|error| error.to_string())?;
    if theirs.all_conformant() != report.conforms() {
        return Err(format!(
            "{} {}: the verdicts differ",
            case.family, case.size
        ));
    }
    let elapsed = timed(|| {
        let _ = black_box(donor::validate_with(&parsed, &data, &map, &options));
    });
    let (allocations, peak) = (run.allocations, run.peak_working_bytes);
    let (family, size) = (case.family, case.size);
    Ok(format!(
        "{family}\t{size}\t{allocations}\t{peak}\t{elapsed}\n"
    ))
}

pub(crate) fn run() -> Made<String> {
    // The donor overflows its stack on a chain of ten thousand nodes, and its
    // time on a dense graph is factorial.
    let families: [(&'static str, &[usize]); 6] = [
        ("inclusions", &[4, 8, 12]),
        ("choices", &[4, 8, 16]),
        ("incoming", &[100, 1_000, 10_000]),
        ("chain", &[100, 1_000]),
        ("dense", &[4, 8]),
        ("records", &[100, 1_000, 10_000]),
    ];
    let mut lines = String::new();
    for (family, sizes) in families {
        for &size in sizes {
            lines += &line(&case(family, size))?;
        }
    }
    Ok(lines)
}
