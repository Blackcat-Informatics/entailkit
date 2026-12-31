// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Short forms of schemas, graphs and accounts.

use entailkit_core::{Amounts, Quantity};
use entailkit_rdf::{Literal, Term, Triple};
use entailkit_session::{Cancellation, Ledger};
use entailkit_shex::{
    Action, Builder, ExprId, Fault, Graph, Inert, Member, NodeConstraint, Plan, Refusal, Report,
    Request, Schema, Selector, Shape, ShapeExpr, TripleExpr, TripleId,
};

/// An account with a ceiling on steps and one on memory.
pub(crate) fn bounded(steps: u64, memory: u64) -> Ledger {
    let quantities = Amounts::UNBOUNDED.with(Quantity::Memory, memory);
    Ledger::new(steps, quantities, &Cancellation::new())
}

pub(crate) fn admitted(schema: &Schema) -> Result<Plan<'_>, Refusal> {
    Request::default().admit(schema, &mut bounded(u64::MAX, u64::MAX))
}

/// A constraint on the triples that leave the node.
pub(crate) fn arc(builder: &mut Builder, predicate: &str, value: Option<ExprId>) -> TripleId {
    directed(builder, false, predicate, value)
}

pub(crate) fn directed(
    builder: &mut Builder,
    inverse: bool,
    predicate: &str,
    value: Option<ExprId>,
) -> TripleId {
    let constraint = TripleExpr::Constraint {
        inverse,
        predicate: predicate.into(),
        value,
        actions: Box::default(),
    };
    builder.triple(None, constraint).unwrap()
}

pub(crate) fn each(builder: &mut Builder, parts: &[TripleId]) -> TripleId {
    let each = TripleExpr::EachOf {
        parts: parts.into(),
        actions: Box::default(),
    };
    builder.triple(None, each).unwrap()
}

pub(crate) fn one(builder: &mut Builder, parts: &[TripleId]) -> TripleId {
    let one = TripleExpr::OneOf {
        parts: parts.into(),
        actions: Box::default(),
    };
    builder.triple(None, one).unwrap()
}

pub(crate) fn repeat(
    builder: &mut Builder,
    part: TripleId,
    min: u64,
    max: Option<u64>,
) -> TripleId {
    let repeat = TripleExpr::Repeat { part, min, max };
    builder.triple(None, repeat).unwrap()
}

/// A node constraint that admits some IRIs.
pub(crate) fn among(builder: &mut Builder, iris: &[&str]) -> ExprId {
    let values = iris.iter().map(|&iri| Member::Iri(iri.into())).collect();
    let node = NodeConstraint {
        values: Some(values),
        ..NodeConstraint::default()
    };
    builder.expr(ShapeExpr::Node(node)).unwrap()
}

/// A shape that names some predicates as extra.
pub(crate) fn shape(builder: &mut Builder, extra: &[&str], expression: TripleId) -> ExprId {
    let shape = Shape {
        extra: extra.iter().map(|&predicate| predicate.into()).collect(),
        expression: Some(expression),
        ..Shape::default()
    };
    builder.expr(ShapeExpr::Shape(shape)).unwrap()
}

/// A shape that every node has.
pub(crate) fn anything(builder: &mut Builder) -> ExprId {
    builder.expr(ShapeExpr::Shape(Shape::default())).unwrap()
}

pub(crate) fn action(name: &str) -> Action {
    Action {
        name: name.into(),
        code: None,
    }
}

/// A schema with one declared shape `s`.
pub(crate) fn single(define: impl FnOnce(&mut Builder) -> ExprId) -> Schema {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let definition = define(&mut builder);
    builder.define(s, definition).unwrap();
    builder.finish()
}

pub(crate) fn literal<'a>(lexical: &'a str, datatype: &'a str) -> Term<'a> {
    Term::Literal(Literal {
        lexical,
        datatype,
        language: None,
        direction: None,
    })
}

/// A graph of IRIs.
pub(crate) fn graph<'a>(triples: &[(&'a str, &'a str, &'a str)]) -> Graph<'a> {
    let triple = |&(subject, predicate, object): &(&'a str, &'a str, &'a str)| Triple {
        subject: Term::Iri(subject),
        predicate,
        object: Term::Iri(object),
    };
    let triples: Vec<Triple<'a>> = triples.iter().map(triple).collect();
    Graph::read(&triples, &mut bounded(u64::MAX, u64::MAX)).unwrap()
}

/// The validation of one node against the shape `s`.
pub(crate) fn check<'g>(
    plan: &Plan<'_>,
    graph: &Graph<'g>,
    node: Term<'g>,
) -> Result<Report<'g>, Fault> {
    let map = [(node, Selector::Shape("s"))];
    plan.validate(graph, &map, &mut Inert, &mut bounded(u64::MAX, u64::MAX))
}

/// The shape `s`, whose triple constraint `t` on `p` takes a nested shape that
/// includes `t`, so that the cycle of nested shapes crosses the inclusion. The
/// nested shape is under `negations` `NOT`s, and both shapes name `extra`.
pub(crate) fn nested_inclusion(negations: usize, extra: &[&str]) -> Schema {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let inclusion = builder
        .triple(None, TripleExpr::Include("t".into()))
        .unwrap();
    let mut value = shape(&mut builder, extra, inclusion);
    for _ in 0..negations {
        value = builder.expr(ShapeExpr::Not(value)).unwrap();
    }
    let labelled = builder
        .triple(
            Some("t"),
            TripleExpr::Constraint {
                inverse: false,
                predicate: "p".into(),
                value: Some(value),
                actions: Box::default(),
            },
        )
        .unwrap();
    let definition = shape(&mut builder, extra, labelled);
    builder.define(s, definition).unwrap();
    builder.finish()
}

/// Whether the node `n` conforms to the shape `s`.
pub(crate) fn conforms(schema: &Schema, triples: &[(&str, &str, &str)]) -> bool {
    let plan = admitted(schema).unwrap();
    let report = check(&plan, &graph(triples), Term::Iri("n")).unwrap();
    report.conforms()
}
