// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A retained plan serves the schema and the request that it was admitted
//! under, and no other. The rest of a request is tested with its parts.

use entailkit_core::Digest;
use entailkit_rdf::Term;
use entailkit_shex::{Pattern, PatternFault, Patterns, Request, Schema};

use super::support::{admitted, arc, check, each, graph, shape, single};

/// One shape with a constraint on each predicate, in the order named.
#[cfg(test)]
fn schema(predicates: &[&str]) -> Schema {
    single(|builder| {
        let parts: Vec<_> = predicates
            .iter()
            .map(|predicate| arc(builder, predicate, None))
            .collect();
        let all = each(builder, &parts);
        shape(builder, &[], all)
    })
}

/// An engine that prepares nothing, told apart by its name.
struct Engine(&'static str);

impl Patterns for Engine {
    fn identity(&self) -> Digest {
        Digest::of(self.0.as_bytes())
    }

    fn prepare(&self, _: &str, _: &str) -> Result<Box<dyn Pattern>, PatternFault> {
        Err(PatternFault::Unsupported)
    }
}

#[test]
fn a_plan_serves_an_equal_schema_and_no_other() {
    let base = schema(&["p", "q"]);
    let plan = admitted(&base).unwrap();
    let request = Request::default();
    assert!(plan.serves(&request, &schema(&["p", "q"])));
    assert!(!plan.serves(&request, &schema(&["p", "r"])));
    assert!(!plan.serves(&request, &schema(&["q", "p"])));
}

#[test]
fn a_plan_does_not_serve_another_limit_or_another_engine() {
    let schema = schema(&["p"]);
    let key = |patterns: Option<&dyn Patterns>, states| {
        let request = Request {
            patterns,
            states,
            ..Request::default()
        };
        request.key(&schema)
    };
    let base = key(Some(&Engine("a")), 10);
    assert_eq!(base, key(Some(&Engine("a")), 10));
    assert_ne!(base, key(Some(&Engine("a")), 11));
    assert_ne!(base, key(Some(&Engine("b")), 10));
    assert_ne!(base, key(None, 10));
}

#[test]
fn a_plan_keeps_nothing_of_a_validation() {
    let schema = schema(&["p"]);
    let plan = admitted(&schema).unwrap();
    let node = Term::Iri("n");
    let (good, bad) = (graph(&[("n", "p", "a")]), graph(&[("n", "q", "a")]));
    let results = [&good, &bad, &good].map(|graph| check(&plan, graph, node).unwrap().conforms());
    assert_eq!(results, [true, false, true]);
}
