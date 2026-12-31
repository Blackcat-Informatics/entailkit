// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The work and the memory of preparation and matching, over families of
//! inputs that grow in one respect each. See the README for the families and
//! the columns.

use std::hint::black_box;
use std::io::Write as _;
use std::time::Instant;

use entailkit_core::{Amounts, Quantity};
use entailkit_rdf::{Literal, Term, Triple};
use entailkit_session::{Cancellation, Ledger};
use entailkit_shex::{
    Bound, BoundKind, Builder, ExprId, Graph, Inert, Member, NodeConstraint, NodeKind, Request,
    Schema, SchemaError, Selector, Shape, ShapeExpr, TripleExpr, TripleId,
};
use thin_rust_alloc_probe::{CountingAllocator, CurrentThreadWindow, Measurement};

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

const INTEGER: &str = "http://www.w3.org/2001/XMLSchema#integer";
const STRING: &str = "http://www.w3.org/2001/XMLSchema#string";

/// The calls that one time is the mean of.
const CALLS: usize = 16;

type Made<T> = Result<T, SchemaError>;

/// The object of a triple: an IRI, or a literal by its datatype.
enum Object {
    Iri(String),
    Literal(String, &'static str),
}

type Fact = (String, &'static str, Object);

/// A schema, a graph and the nodes to check against the shape `s`.
struct Case {
    schema: Schema,
    facts: Vec<Fact>,
    nodes: Vec<String>,
}

fn arc(builder: &mut Builder, inverse: bool, name: &str, value: Option<ExprId>) -> Made<TripleId> {
    let constraint = TripleExpr::Constraint {
        inverse,
        predicate: name.into(),
        value,
        actions: Box::default(),
    };
    builder.triple(None, constraint)
}

fn each(builder: &mut Builder, label: Option<&str>, parts: &[TripleId]) -> Made<TripleId> {
    let each = TripleExpr::EachOf {
        parts: parts.into(),
        actions: Box::default(),
    };
    builder.triple(label, each)
}

fn repeat(builder: &mut Builder, part: TripleId, min: u64, max: Option<u64>) -> Made<TripleId> {
    builder.triple(None, TripleExpr::Repeat { part, min, max })
}

fn node(builder: &mut Builder, node: NodeConstraint) -> Made<ExprId> {
    builder.expr(ShapeExpr::Node(node))
}

fn values(members: Box<[Member]>) -> NodeConstraint {
    NodeConstraint {
        values: Some(members),
        ..NodeConstraint::default()
    }
}

fn kind(kind: NodeKind) -> NodeConstraint {
    NodeConstraint {
        kind: Some(kind),
        ..NodeConstraint::default()
    }
}

fn integer(value: usize) -> Object {
    Object::Literal(value.to_string(), INTEGER)
}

/// Doubles an expression by inclusions, `levels` times.
fn inclusions(builder: &mut Builder, levels: usize) -> Made<TripleId> {
    let mut parts = Vec::new();
    for predicate in ["p", "q"] {
        let part = arc(builder, false, predicate, None)?;
        parts.push(repeat(builder, part, 0, Some(1))?);
    }
    for at in 0..levels {
        let label = format!("t{at}");
        each(builder, Some(&label), &parts)?;
        parts.clear();
        for _ in 0..2 {
            let include = TripleExpr::Include(label.as_str().into());
            parts.push(builder.triple(None, include)?);
        }
    }
    each(builder, None, &parts)
}

fn choices(builder: &mut Builder, size: usize) -> Made<TripleId> {
    let mut parts = Vec::new();
    for from in 0..size {
        let members = (from..size).map(|value| Member::Literal {
            lexical: value.to_string().into(),
            datatype: INTEGER.into(),
            language: None,
            direction: None,
        });
        let value = node(builder, values(members.collect()))?;
        parts.push(arc(builder, false, "p", Some(value))?);
    }
    each(builder, None, &parts)
}

fn record(builder: &mut Builder) -> Made<TripleId> {
    let class = node(builder, values([Member::Iri("T".into())].into()))?;
    let literal = node(builder, kind(NodeKind::Literal))?;
    let least = Bound {
        kind: BoundKind::Integer,
        lexical: "0".into(),
    };
    let positive = NodeConstraint {
        min_inclusive: Some(least),
        ..NodeConstraint::default()
    };
    let positive = node(builder, positive)?;
    let class = arc(builder, false, "type", Some(class))?;
    let name = arc(builder, false, "name", Some(literal))?;
    let age = arc(builder, false, "age", Some(positive))?;
    let age = repeat(builder, age, 0, Some(1))?;
    let mail = arc(builder, false, "mail", None)?;
    let tel = arc(builder, false, "tel", None)?;
    let either = TripleExpr::OneOf {
        parts: [mail, tel].into(),
        actions: Box::default(),
    };
    let either = builder.triple(None, either)?;
    let contact = repeat(builder, either, 1, None)?;
    each(builder, None, &[class, name, age, contact])
}

fn facts(family: &str, size: usize) -> Vec<Fact> {
    let name = |at: usize| format!("n{at}");
    let link = |from: usize, to: usize| (name(from), "p", Object::Iri(name(to)));
    match family {
        "inclusions" => [("p", 1), ("p", 2), ("q", 3)]
            .map(|(predicate, value)| (name(0), predicate, integer(value)))
            .into(),
        "choices" => (0..size).map(|at| (name(0), "p", integer(at))).collect(),
        "incoming" => (1..=size).map(|at| link(at, 0)).collect(),
        "chain" => (0..size).map(|at| link(at, at + 1)).collect(),
        "dense" => (0..size * size)
            .map(|at| link(at / size, at % size))
            .collect(),
        _ => {
            let record = |at: usize| {
                [
                    ("type", Object::Iri("T".to_owned())),
                    ("name", Object::Literal("x".to_owned(), STRING)),
                    ("age", integer(at)),
                    ("mail", Object::Iri("a".to_owned())),
                    ("tel", integer(5)),
                ]
                .map(|(predicate, object)| (name(at), predicate, object))
            };
            (0..size).flat_map(record).collect()
        }
    }
}

fn case(family: &str, size: usize) -> Made<Case> {
    let mut builder = Schema::builder();
    let s = builder.declare("s")?;
    let expression = match family {
        "inclusions" => inclusions(&mut builder, size)?,
        "choices" => choices(&mut builder, size)?,
        "incoming" => {
            let iri = node(&mut builder, kind(NodeKind::Iri))?;
            let part = arc(&mut builder, true, "p", Some(iri))?;
            repeat(&mut builder, part, 1, None)?
        }
        "chain" | "dense" => {
            let again = builder.expr(ShapeExpr::Ref(s))?;
            let next = arc(&mut builder, false, "p", Some(again))?;
            repeat(&mut builder, next, 0, None)?
        }
        _ => record(&mut builder)?,
    };
    let shape = Shape {
        expression: Some(expression),
        ..Shape::default()
    };
    let definition = builder.expr(ShapeExpr::Shape(shape))?;
    builder.define(s, definition)?;
    let nodes = if family == "records" { size } else { 1 };
    Ok(Case {
        schema: builder.finish(),
        facts: facts(family, size),
        nodes: (0..nodes).map(|at| format!("n{at}")).collect(),
    })
}

fn unbounded() -> Ledger {
    Ledger::new(u64::MAX, Amounts::UNBOUNDED, &Cancellation::new())
}

fn measured<T>(run: impl FnOnce() -> T) -> (T, Measurement) {
    let window = CurrentThreadWindow::open();
    let result = run();
    (result, window.close())
}

/// The fewest states with which a validation finishes.
fn states(finishes: impl Fn(u64) -> bool) -> u64 {
    let mut enough = 0;
    while !finishes(enough) {
        enough = enough * 2 + 1;
    }
    // Every limit below `least` is too low.
    let mut least = enough.div_ceil(2);
    while least < enough {
        let middle = u64::midpoint(least, enough);
        if finishes(middle) {
            enough = middle;
        } else {
            least = middle + 1;
        }
    }
    enough
}

fn triple((subject, predicate, object): &Fact) -> Triple<'_> {
    Triple {
        subject: Term::Iri(subject),
        predicate,
        object: match object {
            Object::Iri(iri) => Term::Iri(iri),
            Object::Literal(lexical, datatype) => Term::Literal(Literal {
                lexical,
                datatype,
                language: None,
                direction: None,
            }),
        },
    }
}

fn line(family: &str, size: usize) -> Result<String, String> {
    let case = case(family, size).map_err(|error| format!("{error:?}"))?;
    let triples: Vec<_> = case.facts.iter().map(triple).collect();
    let graph = Graph::read(&triples, &mut unbounded()).map_err(|stop| format!("{stop:?}"))?;
    let nodes = case.nodes.iter();
    let map: Vec<_> = nodes
        .map(|node| (Term::Iri(node), Selector::Shape("s")))
        .collect();

    let mut account = unbounded();
    let (plan, prepared) = measured(|| Request::default().admit(&case.schema, &mut account));
    let plan = plan.map_err(|refusal| format!("{refusal:?}"))?;
    let admission = account.work().steps;
    let mut account = unbounded();
    let before = account.levels().held().of(Quantity::Memory);
    let (report, run) = measured(|| plan.validate(&graph, &map, &mut Inert, &mut account));
    let report = report.map_err(|fault| format!("{fault:?}"))?;
    let charged = account.levels().peak().of(Quantity::Memory) - before;
    let states = states(|states| {
        let request = Request {
            states,
            ..Request::default()
        };
        let plan = request.admit(&case.schema, &mut unbounded());
        plan.is_ok_and(|plan| {
            let report = plan.validate(&graph, &map, &mut Inert, &mut unbounded());
            report.is_ok()
        })
    });
    let start = Instant::now();
    for _ in 0..CALLS {
        let _ = black_box(plan.validate(&graph, &map, &mut Inert, &mut unbounded()));
    }
    let elapsed = start.elapsed().as_nanos() / CALLS as u128;
    let columns = [
        admission,
        plan.occurrences() as u64,
        plan.slots() as u64,
        prepared.allocations,
        prepared.peak_working_bytes.unsigned_abs(),
        prepared.retained_bytes.unsigned_abs(),
        states,
        account.work().steps,
        run.allocations,
        charged,
        run.peak_working_bytes.unsigned_abs(),
        run.retained_bytes.unsigned_abs(),
    ];
    let columns = columns.map(|column| column.to_string()).join("\t");
    let conforms = report.conforms();
    Ok(format!(
        "{family}\t{size}\t{conforms}\t{columns}\t{elapsed}\n"
    ))
}

#[expect(
    clippy::disallowed_methods,
    reason = "the measurement binary owns its output stream"
)]
fn main() -> Result<(), String> {
    let families = [
        ("inclusions", [4, 8, 12]),
        ("choices", [4, 8, 16]),
        ("incoming", [100, 1_000, 10_000]),
        ("chain", [100, 1_000, 10_000]),
        ("dense", [4, 8, 64]),
        ("records", [100, 1_000, 10_000]),
    ];
    for (family, sizes) in families {
        for size in sizes {
            let written = std::io::stdout().write_all(line(family, size)?.as_bytes());
            written.map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}
