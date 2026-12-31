// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Node constraints and the pattern capability. The engine here handles a
//! literal expression with optional `^` and `$` anchors and the `i` flag, and
//! faults on everything else.

use entailkit_core::Digest;
use entailkit_rdf::{Literal, Term, Triple};
use entailkit_shex::{
    Bound, BoundKind, Exclusion, Fault, Finding, Graph, Inert, Member, NodeConstraint, NodeKind,
    Pattern, PatternFacet, PatternFault, Patterns, Refusal, Request, Schema, SchemaError, Selector,
    Shape, ShapeExpr, Space,
};

use super::support::{
    admitted, among, arc, bounded, check, directed, each, literal, shape, single,
};

const DATE_TIME: &str = "http://www.w3.org/2001/XMLSchema#dateTime";
/// A valid date in a year that the library does not read.
const FAR: &str = "99999999999999999999999999-01-01T00:00:00Z";

/// An engine for literal expressions, told apart by its name.
struct Anchored(&'static str);

#[derive(Debug)]
struct Prepared {
    body: String,
    start: bool,
    end: bool,
    fold: bool,
}

impl Patterns for Anchored {
    fn identity(&self) -> Digest {
        Digest::of(self.0.as_bytes())
    }

    fn prepare(&self, source: &str, flags: &str) -> Result<Box<dyn Pattern>, PatternFault> {
        let fold = match flags {
            "" => false,
            "i" => true,
            _ => return Err(PatternFault::Unsupported),
        };
        let start = source.starts_with('^');
        let body = source.strip_prefix('^').unwrap_or(source);
        let end = body.ends_with('$');
        let body = body.strip_suffix('$').unwrap_or(body);
        if body.contains(['.', '*', '+', '?', '(', '[', '{', '|', '\\']) {
            return Err(PatternFault::Unsupported);
        }
        let body = if fold {
            body.to_lowercase()
        } else {
            body.into()
        };
        Ok(Box::new(Prepared {
            body,
            start,
            end,
            fold,
        }))
    }
}

impl Pattern for Prepared {
    fn matches(&self, value: &str) -> Result<bool, PatternFault> {
        let value = if self.fold {
            value.to_lowercase()
        } else {
            value.into()
        };
        Ok(match (self.start, self.end) {
            (true, true) => value == self.body,
            (true, false) => value.starts_with(&self.body),
            (false, true) => value.ends_with(&self.body),
            (false, false) => value.contains(&self.body),
        })
    }
}

#[cfg(test)]
fn schema(constraint: NodeConstraint) -> Schema {
    single(|builder| builder.expr(ShapeExpr::Node(constraint)).unwrap())
}

#[cfg(test)]
fn patterned(source: &str, flags: &str) -> NodeConstraint {
    NodeConstraint {
        pattern: Some(PatternFacet {
            source: source.into(),
            flags: flags.into(),
        }),
        ..NodeConstraint::default()
    }
}

#[cfg(test)]
fn string(lexical: &str) -> Term<'_> {
    literal(lexical, "http://www.w3.org/2001/XMLSchema#string")
}

/// Which of the nodes satisfy the constraint.
#[cfg(test)]
fn holds(constraint: NodeConstraint, nodes: &[Term<'_>]) -> Vec<bool> {
    let schema = schema(constraint);
    let request = Request {
        patterns: Some(&Anchored("a")),
        ..Request::default()
    };
    let plan = request.admit(&schema, &mut bounded(100, u64::MAX)).unwrap();
    let graph = Graph::read(&[], &mut bounded(0, u64::MAX)).unwrap();
    let map: Vec<_> = nodes
        .iter()
        .map(|&node| (node, Selector::Shape("s")))
        .collect();
    let report = plan
        .validate(&graph, &map, &mut Inert, &mut bounded(1_000, u64::MAX))
        .unwrap();
    report.findings().iter().map(Finding::conforms).collect()
}

#[test]
fn a_node_kind_admits_its_terms_alone() {
    let inner = Triple {
        subject: Term::Iri("s"),
        predicate: "p",
        object: Term::Iri("o"),
    };
    let nodes = [
        Term::Iri("a"),
        Term::Blank("b"),
        string("c"),
        Term::Triple(&inner),
    ];
    let of = |kind| {
        holds(
            NodeConstraint {
                kind: Some(kind),
                ..NodeConstraint::default()
            },
            &nodes,
        )
    };
    assert_eq!(of(NodeKind::Iri), [true, false, false, false]);
    assert_eq!(of(NodeKind::Blank), [false, true, false, false]);
    assert_eq!(of(NodeKind::NonLiteral), [true, true, false, true]);
    assert_eq!(of(NodeKind::Literal), [false, false, true, false]);
}

#[test]
fn lengths_count_code_points_at_each_bound() {
    let nodes = [string("é"), string("éé"), string("ééé")];
    let exact = NodeConstraint {
        length: Some(2),
        ..NodeConstraint::default()
    };
    assert_eq!(holds(exact, &nodes), [false, true, false]);
    let range = NodeConstraint {
        min_length: Some(2),
        max_length: Some(3),
        ..NodeConstraint::default()
    };
    assert_eq!(holds(range, &nodes), [false, true, true]);
}

#[test]
fn a_pattern_is_unanchored_unless_it_anchors_and_takes_its_flags() {
    let nodes = [string("ab"), string("xaby"), string("AB")];
    assert_eq!(holds(patterned("ab", ""), &nodes), [true, true, false]);
    assert_eq!(holds(patterned("^ab$", ""), &nodes), [true, false, false]);
    assert_eq!(holds(patterned("^ab$", "i"), &nodes), [true, false, true]);
}

#[test]
fn a_pattern_without_an_engine_or_beyond_it_refuses_the_schema() {
    let schema = schema(patterned("a+", ""));
    let refusal = |patterns| {
        let request = Request {
            patterns,
            ..Request::default()
        };
        request.admit(&schema, &mut bounded(100, u64::MAX)).err()
    };
    assert_eq!(refusal(None), Some(Refusal::NoPatterns));
    assert_eq!(
        refusal(Some(&Anchored("a"))),
        Some(Refusal::Pattern {
            source: "a+".into(),
            fault: PatternFault::Unsupported,
        })
    );
}

#[cfg(test)]
fn xsd(name: &str) -> String {
    format!("http://www.w3.org/2001/XMLSchema#{name}")
}

#[cfg(test)]
fn at_most(kind: BoundKind, lexical: &str) -> NodeConstraint {
    NodeConstraint {
        max_inclusive: Some(Bound {
            kind,
            lexical: lexical.into(),
        }),
        ..NodeConstraint::default()
    }
}

#[test]
fn a_decimal_bound_is_exact_and_a_double_bound_takes_the_nearest_value() {
    let decimal = xsd("decimal");
    let just_above = [literal("1500.0000000000000001", &decimal)];
    assert_eq!(
        holds(at_most(BoundKind::Integer, "1500"), &just_above),
        [false]
    );
    assert_eq!(
        holds(at_most(BoundKind::Double, "1.5E3"), &just_above),
        [true]
    );
}

#[test]
fn a_numeric_facet_asks_for_a_valid_number() {
    let (integer, byte, double) = (xsd("integer"), xsd("byte"), xsd("double"));
    let nodes = [
        literal("-7", &integer),
        literal("x", &integer),
        literal("300", &byte),
        literal("NaN", &double),
        literal("-INF", &double),
        string("1"),
        Term::Iri("1"),
    ];
    let bounded = holds(at_most(BoundKind::Integer, "5"), &nodes);
    assert_eq!(bounded, [true, false, false, false, true, false, false]);
}

#[test]
fn digits_count_without_the_zeros_that_do_not_matter() {
    let (decimal, double) = (xsd("decimal"), xsd("double"));
    let nodes = [
        literal("0012.3400", &decimal),
        literal("123.45", &decimal),
        literal("1.234", &decimal),
        literal("1.2", &double),
    ];
    let facets = NodeConstraint {
        total_digits: Some(4),
        fraction_digits: Some(2),
        ..NodeConstraint::default()
    };
    assert_eq!(holds(facets, &nodes), [true, false, false, false]);
}

#[test]
fn a_bound_that_is_not_a_number_of_its_kind_is_refused() {
    let refused = |kind, lexical| {
        let constraint = ShapeExpr::Node(at_most(kind, lexical));
        Schema::builder().expr(constraint).err()
    };
    for (kind, lexical) in [(BoundKind::Integer, "1.5"), (BoundKind::Double, "NaN")] {
        assert!(matches!(
            refused(kind, lexical),
            Some(SchemaError::InvalidBound(_))
        ));
    }
    assert_eq!(refused(BoundKind::Double, "INF"), None);
}

#[cfg(test)]
fn tagged<'a>(lexical: &'a str, language: &'a str) -> Term<'a> {
    Term::Literal(Literal {
        lexical,
        datatype: "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString",
        language: Some(language),
        direction: None,
    })
}

#[cfg(test)]
fn stem(space: Space, stem: &str, except: Exclusion) -> NodeConstraint {
    let member = Member::Stem {
        space,
        stem: Some(stem.into()),
        except: [except].into(),
    };
    NodeConstraint {
        values: Some([member].into()),
        ..NodeConstraint::default()
    }
}

#[test]
fn a_stem_reads_its_own_space_and_leaves_out_its_exclusions() {
    let nodes = [
        Term::Iri("ex:a"),
        Term::Iri("ex:b"),
        Term::Iri("ex:bc"),
        string("ex:a"),
    ];
    let exact = stem(Space::Iri, "ex:", Exclusion::Exact("ex:b".into()));
    assert_eq!(holds(exact, &nodes), [true, false, true, false]);
    let wide = stem(Space::Iri, "ex:", Exclusion::Stem("ex:b".into()));
    assert_eq!(holds(wide, &nodes), [true, false, false, false]);
}

#[test]
fn a_language_stem_ends_at_a_hyphen_and_ignores_case() {
    let nodes = [
        tagged("a", "fr"),
        tagged("a", "FR-be"),
        tagged("a", "frc"),
        tagged("a", "fr-CH"),
        string("fr"),
    ];
    let french = stem(Space::Language, "fr", Exclusion::Exact("fr-ch".into()));
    assert_eq!(holds(french, &nodes), [true, true, false, false, false]);
}

#[test]
fn a_triple_term_is_a_node_that_its_reifier_leads_to() {
    let inner = Triple {
        subject: Term::Iri("s"),
        predicate: "p",
        object: Term::Iri("o"),
    };
    let other = Triple {
        object: Term::Iri("x"),
        ..inner
    };
    let reifies = |object| Triple {
        subject: Term::Iri("r"),
        predicate: "reifies",
        object,
    };
    let schema = single(|builder| {
        let source = among(builder, &["r"]);
        let constraint = directed(builder, true, "reifies", Some(source));
        shape(builder, &[], constraint)
    });
    let plan = Request::default()
        .admit(&schema, &mut bounded(100, u64::MAX))
        .unwrap();
    let copy = inner;
    let graph = Graph::read(
        &[reifies(Term::Triple(&inner))],
        &mut bounded(100, u64::MAX),
    )
    .unwrap();
    let map = [&copy, &other].map(|triple| (Term::Triple(triple), Selector::Shape("s")));
    let report = plan
        .validate(&graph, &map, &mut Inert, &mut bounded(100, u64::MAX))
        .unwrap();
    let results: Vec<bool> = report.findings().iter().map(Finding::conforms).collect();
    assert_eq!(results, [true, false]);
}

#[test]
fn a_reifier_leads_to_its_triple_term_and_its_annotations() {
    let stated = Triple {
        subject: Term::Iri("s"),
        predicate: "p",
        object: Term::Iri("o"),
    };
    let from = |predicate, object| Triple {
        subject: Term::Iri("r"),
        predicate,
        object,
    };
    let schema = |annotations: &[&str]| {
        single(|builder| {
            let source = NodeConstraint {
                kind: Some(NodeKind::NonLiteral),
                ..NodeConstraint::default()
            };
            let source = builder.expr(ShapeExpr::Node(source)).unwrap();
            let mut parts = vec![arc(builder, "reifies", Some(source))];
            for annotation in annotations {
                let value = among(builder, &["a"]);
                parts.push(arc(builder, annotation, Some(value)));
            }
            let shape = Shape {
                closed: true,
                expression: Some(each(builder, &parts)),
                ..Shape::default()
            };
            builder.expr(ShapeExpr::Shape(shape)).unwrap()
        })
    };
    let triples = [
        from("reifies", Term::Triple(&stated)),
        from("source", Term::Iri("a")),
    ];
    let graph = Graph::read(&triples, &mut bounded(100, u64::MAX)).unwrap();
    let conforms = |annotations: &[&str]| {
        let schema = schema(annotations);
        let plan = admitted(&schema).unwrap();
        check(&plan, &graph, Term::Iri("r")).unwrap().conforms()
    };
    assert!(conforms(&["source"]));
    // A closed shape sees the annotation, and one more is missed.
    assert!(!conforms(&[]));
    assert!(!conforms(&["source", "date"]));
}

/// An engine whose expressions reach a limit on the string `long`.
struct Limited;

#[derive(Debug)]
struct Short;

impl Patterns for Limited {
    fn identity(&self) -> Digest {
        Digest::of(b"limited")
    }

    fn prepare(&self, _: &str, _: &str) -> Result<Box<dyn Pattern>, PatternFault> {
        Ok(Box::new(Short))
    }
}

impl Pattern for Short {
    fn matches(&self, value: &str) -> Result<bool, PatternFault> {
        if value == "long" {
            Err(PatternFault::Limit)
        } else {
            Ok(value == "short")
        }
    }
}

#[test]
fn a_constraint_without_an_answer_is_no_verdict_below_a_negation_or_a_choice() {
    let request = Request {
        patterns: Some(&Limited),
        ..Request::default()
    };
    // The parts of the choice are the constraint and one that holds always.
    let run = |constraint: &NodeConstraint, negated: bool, node: Term<'_>| {
        let mut tried = None;
        let schema = single(|builder| {
            let expr = ShapeExpr::Node(constraint.clone());
            let part = builder.expr(expr).unwrap();
            tried = Some(part);
            if negated {
                return builder.expr(ShapeExpr::Not(part)).unwrap();
            }
            let any = builder.expr(ShapeExpr::Shape(Shape::default())).unwrap();
            builder.expr(ShapeExpr::Or([part, any].into())).unwrap()
        });
        let mut account = bounded(u64::MAX, u64::MAX);
        let plan = request.admit(&schema, &mut account).unwrap();
        let graph = Graph::read(&[], &mut account).unwrap();
        let result = check(&plan, &graph, node).map(|report| report.conforms());
        (result, tried.unwrap())
    };
    let pattern = patterned("any", "");
    let dated = NodeConstraint {
        datatype: Some(DATE_TIME.into()),
        ..NodeConstraint::default()
    };
    for negated in [true, false] {
        // A constraint that holds, then one that is broken, then no answer.
        let results = [("short", !negated), ("other", true)];
        for (value, conforms) in results {
            assert_eq!(run(&pattern, negated, string(value)).0, Ok(conforms));
        }
        let (result, expr) = run(&pattern, negated, string("long"));
        let fault = PatternFault::Limit;
        assert_eq!(result, Err(Fault::Pattern { expr, fault }));

        let results = [("2026-12-31T00:00:00Z", !negated), ("never", true)];
        for (value, conforms) in results {
            let node = literal(value, DATE_TIME);
            assert_eq!(run(&dated, negated, node).0, Ok(conforms));
        }
        let far = literal(FAR, DATE_TIME);
        let (result, expr) = run(&dated, negated, far);
        assert_eq!(result, Err(Fault::Value(expr)));
    }
}
