// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measure graph selection around the checked materializer. See the README
//! for the source grammar and the distinction between rows and proof steps.

use std::fmt::Write as _;
use std::hint::black_box;
use std::io::Write as _;
use std::mem::{size_of, size_of_val};
use std::time::Instant;

use entailkit::entailment::{Literal, Profile, Term, Triple};
use entailkit::{
    Cancellation, Charge, Engine, Evaluation, Grounds, HostGrant, Regime, ResourceEnvelope,
    ScopeGrant, Step,
};
use thin_rust_alloc_probe::{CountingAllocator, CurrentThreadWindow};

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const QUOTED: Triple<'_> = Triple {
    subject: Term::Iri("urn:a"),
    predicate: "urn:p",
    object: Term::Iri("urn:b"),
};

type Graph<'a> = Vec<Triple<'a>>;

fn term(text: &str) -> Term<'_> {
    if text == "*" {
        Term::Triple(&QUOTED)
    } else if let Some(language) = text.strip_prefix('@') {
        Term::Literal(Literal {
            lexical: "x",
            datatype: "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString",
            language: Some(language),
            direction: None,
        })
    } else if let Some(name) = text.strip_prefix("_:") {
        Term::Blank(name)
    } else {
        Term::Iri(text)
    }
}

fn graph(input: &str) -> Result<Graph<'_>, String> {
    input
        .lines()
        .map(|line| {
            let mut fields = line.split_whitespace();
            match (fields.next(), fields.next(), fields.next(), fields.next()) {
                (Some(s), Some(predicate), Some(o), None) => Ok(Triple {
                    subject: term(s),
                    predicate,
                    object: term(o),
                }),
                _ => Err(format!("expected three tokens in {line:?}")),
            }
        })
        .collect()
}

/// Only the two pinned conformance questions project a subset of the closure.
fn token(value: Term<'_>) -> Result<&str, String> {
    match value {
        Term::Iri(iri) => Ok(iri),
        Term::Triple(inner) if *inner == QUOTED => Ok("*"),
        Term::Literal(literal)
            if literal.lexical == "x"
                && literal
                    .language
                    .is_some_and(|tag| tag.eq_ignore_ascii_case("en")) =>
        {
            Ok("@en")
        }
        _ => Err(format!("unregistered output {value:?}")),
    }
}

fn project(profile: Profile, row: Triple<'_>) -> bool {
    match profile {
        Profile::Simple | Profile::RdfsSix | Profile::D | Profile::OwlRl | Profile::OwlRlDomain => {
            true
        }
        Profile::Rdf => {
            row.subject == Term::Iri("http://example.org/ns#b")
                && row.predicate == TYPE
                && row.object == Term::Iri("http://www.w3.org/1999/02/22-rdf-syntax-ns#Property")
        }
        Profile::Rdfs => {
            row.predicate == TYPE && row.object == Term::Iri("http://example.org/ns#c2")
        }
    }
}

#[derive(Default)]
struct Costs {
    charges: [u64; Charge::ALL.len()],
    calls: usize,
    proof: usize,
    query_ns: u128,
    translation_ns: u128,
}

impl Costs {
    fn spent(&self) -> u64 {
        self.charges.iter().sum()
    }

    // Count the live payload of the ground proof. A chase has another
    // representation and appears only in the two conformance runs.
    fn evidence(&mut self, grounds: &Grounds) {
        if let Grounds::Closure(closure) = grounds {
            let tables = &*closure.interpretation.tables;
            let steps = &*closure.derivation.steps;
            self.proof += size_of_val(closure) + size_of_val(tables) + size_of_val(steps);
            for table in tables {
                self.proof += size_of_val(&*table.rows);
                for row in &table.rows {
                    self.proof += size_of_val(&**row);
                }
            }
            for step in steps {
                if let Step::Rule {
                    substitution,
                    premises,
                    ..
                } = step
                {
                    self.proof += size_of_val(&**substitution) + size_of_val(&**premises);
                }
            }
        }
    }

    fn solve(
        &mut self,
        engine: &Engine,
        regime: Regime,
        rows: &[Triple<'_>],
    ) -> Result<Option<String>, String> {
        let resource = ResourceEnvelope {
            steps: regime.resource.steps - self.spent(),
            ..regime.resource
        };
        if resource.steps == 0 {
            return Ok(None);
        }
        let result = engine.materialize(rows, &Regime { resource, ..regime }, &Cancellation::new());
        let run = result
            .report
            .run
            .ok_or_else(|| format!("no attempt for {:?}", result.report.input))?;
        self.calls += 1;
        for (cost, charge) in self.charges.iter_mut().zip(Charge::ALL) {
            *cost += run.spend.of(charge);
        }
        if let Evaluation::Stopped(_) = result.report.evaluation {
            return Ok(None);
        }
        let triples = result.triples.ok_or("missing checked output")?;
        self.evidence(&result.certificate.ok_or("missing certificate")?.grounds);
        let start = Instant::now();
        let mut count = 0;
        for _ in 0..16 {
            count += black_box(&triples)
                .iter()
                .filter(|row| row.predicate == TYPE)
                .count();
        }
        self.query_ns += start.elapsed().as_nanos();
        let mut output = format!("{count}\n");
        for row in triples.iter().filter(|row| project(regime.profile, *row)) {
            writeln!(
                output,
                "{} {} {}",
                token(row.subject)?,
                row.predicate,
                token(row.object)?
            )
            .map_err(|error| error.to_string())?;
        }
        Ok(Some(output))
    }
}

struct Marked<'a> {
    row: Triple<'a>,
    context: usize,
    positive: bool,
}

/// Choose the operator once. The uniform path scans its tagged relation for
/// each selection. Other paths have neither a sign nor a context on a row.
enum Plan<'a> {
    Plain(Vec<Graph<'a>>),
    Uniform(Vec<Marked<'a>>, usize),
    Shared(Vec<Graph<'a>>),
    Separate(Vec<(Engine, Graph<'a>)>),
}

fn admit<'a>(layout: &str, text: &'a str, engine: &Engine) -> Result<Plan<'a>, String> {
    let graphs = text.split("\n\n").map(graph);
    match layout {
        "plain" => Ok(Plan::Plain(graphs.collect::<Result<_, _>>()?)),
        "uniform" => {
            let mut marked = Vec::new();
            let mut count = 0;
            for rows in graphs {
                marked.extend(rows?.into_iter().map(|row| Marked {
                    row,
                    context: count,
                    positive: true,
                }));
                count += 1;
            }
            Ok(Plan::Uniform(marked, count))
        }
        "specialized" => {
            let rows: Vec<_> = graphs.collect::<Result<_, _>>()?;
            Ok(if rows.len() == 1 {
                Plan::Plain(rows)
            } else {
                Plan::Shared(rows)
            })
        }
        "separate" => Ok(Plan::Separate(
            graphs
                .map(|rows| rows.map(|graph| (engine.clone(), graph)))
                .collect::<Result<_, _>>()?,
        )),
        _ => Err(format!("unknown layout {layout}")),
    }
}

fn snapshot(
    layout: &str,
    text: &str,
    regime: Regime,
    costs: &mut Costs,
    answers: &mut String,
) -> Result<bool, String> {
    let start = Instant::now();
    let engine = Engine::new(HostGrant {
        resource: regime.resource,
        scopes: ScopeGrant::Any,
    });
    let plan = admit(layout, text, &engine)?;
    costs.translation_ns += start.elapsed().as_nanos();
    let mut outputs = Vec::<String>::new();
    match plan {
        Plan::Plain(graphs) => {
            for rows in &graphs {
                let Some(answer) = costs.solve(&engine, regime, rows)? else {
                    return Ok(false);
                };
                outputs.push(answer);
            }
        }
        Plan::Uniform(marked, count) => {
            for index in 0..count {
                let start = Instant::now();
                let selected: Vec<_> = marked
                    .iter()
                    .filter(|entry| entry.positive && entry.context == index)
                    .map(|entry| entry.row)
                    .collect();
                costs.translation_ns += start.elapsed().as_nanos();
                let Some(answer) = costs.solve(&engine, regime, &selected)? else {
                    return Ok(false);
                };
                outputs.push(answer);
            }
        }
        Plan::Shared(graphs) => {
            for (index, rows) in graphs.iter().enumerate() {
                let start = Instant::now();
                let prior = graphs[..index].iter().position(|other| other == rows);
                costs.translation_ns += start.elapsed().as_nanos();
                if let Some(prior) = prior {
                    outputs.push(outputs[prior].clone());
                } else {
                    let Some(answer) = costs.solve(&engine, regime, rows)? else {
                        return Ok(false);
                    };
                    outputs.push(answer);
                }
            }
        }
        Plan::Separate(engines) => {
            for (own, rows) in &engines {
                let Some(answer) = costs.solve(own, regime, rows)? else {
                    return Ok(false);
                };
                outputs.push(answer);
            }
        }
    }
    for output in outputs {
        answers.push_str(&output);
        answers.push('\n');
    }
    Ok(true)
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let [_, layout, profile, limit, path] = args.as_slice() else {
        return Err("expected layout, profile, steps and input file".into());
    };
    let profile = match profile.as_str() {
        "simple" => Profile::Simple,
        "rdf" => Profile::Rdf,
        "rdfs" => Profile::Rdfs,
        "six" => Profile::RdfsSix,
        _ => return Err(format!("unknown profile {profile}")),
    };
    let steps = limit.parse::<u64>().map_err(|error| error.to_string())?;
    let regime = Regime {
        profile,
        resource: ResourceEnvelope {
            source_units: 1 << 22,
            expanded_occurrences: 1 << 22,
            steps,
            ..ResourceEnvelope::UNBOUNDED
        },
    };
    let input = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    if steps == 0 {
        black_box(input);
        return Ok(());
    }
    let mut costs = Costs::default();
    let mut answers = String::new();
    let mut times = Vec::new();
    let mut complete = true;
    let window = CurrentThreadWindow::open();
    for text in input.trim_end().split("\n\n\n") {
        let start = Instant::now();
        complete = snapshot(layout, text, regime, &mut costs, &mut answers)?;
        times.push(start.elapsed().as_nanos());
        if !complete {
            answers.clear();
            break;
        }
    }
    let memory = window.close();
    let width = if layout == "uniform" {
        size_of::<Marked<'_>>()
    } else {
        size_of::<Triple<'_>>()
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "the binary owns its output stream"
    )]
    let mut output = std::io::stdout().lock();
    writeln!(output, "{{\"complete\":{complete},\"steps\":{},\"charges\":{:?},\"calls\":{},\"proof_bytes\":{},\"row_bytes\":{width},\"query_ns\":{},\"translation_ns\":{},\"snapshot_ns\":{times:?},\"peak_bytes\":{},\"allocations\":{},\"requested_bytes\":{},\"retained_bytes\":{}}}\n{answers}",
        costs.spent(), costs.charges, costs.calls, costs.proof, costs.query_ns, costs.translation_ns,
        memory.peak_working_bytes, memory.allocations, memory.requested_bytes, memory.retained_bytes)
        .map_err(|error| error.to_string())
}
