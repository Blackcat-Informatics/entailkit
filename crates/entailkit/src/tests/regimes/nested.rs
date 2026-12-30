// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Created nodes inside the triple terms of a graph: the triples that hold
//! with them, their labels, the check of the triple terms that the rules
//! build, and a closure computed apart from the engine.

use super::*;
use crate::Value::{Constant, Quoted, Witness};

mod reference;

const NOTHING_INSIDE: Triple<'_> = about("c", "d", Term::Iri("o"));

const fn about<'a>(subject: &'a str, predicate: &'a str, object: Term<'a>) -> Triple<'a> {
    Triple {
        subject: Term::Iri(subject),
        predicate,
        object,
    }
}

/// The created node that a line holds between two texts.
fn node_in(done: &Materialized<'_, '_>, before: &str, after: &str) -> Vec<String> {
    let label = |line: String| {
        let label = line.strip_prefix(before)?.strip_suffix(after)?;
        let label = label.strip_prefix("_:")?;
        (created(&line) && !label.contains(' ')).then(|| label.to_string())
    };
    written(done).into_iter().filter_map(label).collect()
}

/// INVARIANT: the example of the specification for `rdfs14`. The triple term
/// inside another has a node, which stands in its place in the outer one and is
/// a proposition. A graph that is the same but for the inner triple term has
/// neither a node inside the outer triple term nor a proposition for one.
#[test]
fn a_nested_triple_term_has_its_node_in_the_outer_one() {
    let deep = about("e", "f", Term::Iri("g"));
    let outer = about("c", "d", Term::Triple(&deep));
    let run = |outer| complete(Profile::Rdfs, &[about("a", "b", Term::Triple(outer))]);
    let done = run(&outer);
    let [inner] = &node_in(&done, "a b <<c d ", ">>")[..] else {
        panic!("the inner triple term has one node");
    };
    let [whole] = &node_at(&done, "a b ")[..] else {
        panic!("the outer triple term has one node");
    };
    assert_ne!(inner, whole);
    let held = numbered(&done, &[inner.clone(), whole.clone()]);
    let expected = [
        "a b <<c d <<e f g>>>>",
        "a b <<c d _:0>>",
        "a b _:1",
        "_:0 rdf:type rdfs:Proposition",
        "_:0 rdf:type rdfs:Resource",
        "_:1 rdf:type rdfs:Proposition",
        "_:1 rdf:type rdfs:Resource",
    ];
    let shown = |line: &&String| {
        line.starts_with("a b ") || line.starts_with("_:0 ") || line.starts_with("_:1 ")
    };
    let found: BTreeSet<_> = held.iter().filter(shown).cloned().collect();
    assert_eq!(found, lines(expected));

    let nearest = run(&NOTHING_INSIDE);
    assert_eq!(node_in(&nearest, "a b <<c d ", ">>"), [""; 0]);
    // One proposition is the outer triple term, and one is that of `rdfs14a`.
    assert_eq!(members(&nearest, "rdfs:Proposition").len(), 2);
    assert_eq!(members(&done, "rdfs:Proposition").len(), 3);
    assert_eq!(creating(&nearest)[1], (Rule::Rdfs14, 1));
    assert_eq!(creating(&done)[1], (Rule::Rdfs14, 2));
}

/// INVARIANT: the labels of the nodes of the example are a function of what
/// they are created for, so a host can store them.
#[test]
fn the_labels_inside_a_built_triple_term_are_stable() {
    let deep = about("e", "f", Term::Iri("g"));
    let outer = about("c", "d", Term::Triple(&deep));
    let done = complete(Profile::Rdfs, &[about("a", "b", Term::Triple(&outer))]);
    assert_eq!(
        node_in(&done, "a b <<c d ", ">>"),
        ["ek3df221b1aa348da7f8a1118ad11f933f5c63d187a091ba58a2ecf6ddae2d6116"]
    );
    assert_eq!(
        node_at(&done, "a b "),
        ["ek6c7177deabc7c42c9010f2b0fcdcd8fe233d767f291865e2ec0fc3beb904952b"]
    );
}

/// COUNTEREXAMPLE: a literal inside a triple term has the node that its
/// occurrence as an object has, at every depth and whatever the case of its
/// language tag. A node for each occurrence or for each spelling would give
/// more than one.
#[test]
fn a_literal_inside_a_triple_term_shares_its_node() {
    let language = full("rdf:langString");
    let literal = |tag| Term::Literal(tagged(&language, tag));
    let inner = about("c", "d", literal("EN"));
    let deeper = about("e", "f", Term::Triple(&inner));
    let graph = [
        about("a", "p", literal("en")),
        about("a", "q", Term::Triple(&inner)),
        about("a", "r", Term::Triple(&deeper)),
    ];
    let done = complete(Profile::Rdf, &graph);
    assert_eq!(creating(&done), [(Rule::RdfD1, 1), (Rule::RdfD1a, 3)]);
    let node = node_at(&done, "a p ");
    assert_eq!(node.len(), 1);
    assert_eq!(node_in(&done, "a q <<c d ", ">>"), node);
    assert_eq!(node_in(&done, "a r <<e f <<c d ", ">>>>"), node);
    assert_eq!(members(&done, "rdf:langString").len(), 2);

    // The literal has the node when it is inside a triple term alone.
    let done = complete(Profile::Rdf, &graph[1..2]);
    assert_eq!(node_in(&done, "a q <<c d ", ">>"), node);
}

/// COUNTEREXAMPLE: a label that the graph holds only inside a triple term
/// keeps its place, and the node inside another triple term that would have
/// that label takes the next one. One label for both would make the literal
/// and the node of the graph one thing.
#[test]
fn a_label_inside_a_triple_term_is_not_given_to_a_nested_node() {
    let inner = about("c", "d", Term::Literal(plain("x")));
    let stated = about("a", "p", Term::Triple(&inner));
    let nested = |graph: &[Triple<'_>]| {
        let done = complete(Profile::Rdf, graph);
        let [label] = &node_in(&done, "a p <<c d ", ">>")[..] else {
            panic!("the literal has one node");
        };
        (label.clone(), written(&done))
    };
    let (first, _) = nested(&[stated]);
    let held = about("s", "q", Term::Blank(&first));
    let (second, lines) = nested(&[stated, about("b", "p", Term::Triple(&held))]);
    assert_eq!(second, format!("{first}-1"));
    assert!(lines.contains(&format!("b p <<s q _:{first}>>")));
    assert!(!lines.contains(&format!("_:{first} rdf:type {XSD_STRING}")));
    assert!(lines.contains(&format!("_:{second} rdf:type {XSD_STRING}")));
}

/// INVARIANT: a triple term of an output is a triple term of the input that
/// states it, by itself and inside another one. It is equal to one that is
/// written out, and both give one closure with one identity.
#[test]
fn a_built_triple_term_is_read_as_what_it_states() {
    let deep = about("e", "f", Term::Literal(plain("x")));
    let outer = about("c", "d", Term::Triple(&deep));
    let first = complete(Profile::Rdf, &[about("a", "b", Term::Triple(&outer))]);
    let triples = first.triples.as_ref().expect("the triples");
    let built = triples
        .iter()
        .find(|triple| matches!(triple.object, Term::Built(_)) && triple.subject == Term::Iri("a"));
    let built = built.expect("the literal has a node inside the triple term");
    let [node] = &node_in(&first, "a b <<c d <<e f ", ">>>>")[..] else {
        panic!("the literal has one node");
    };
    let written_deep = about("e", "f", Term::Blank(node));
    let written_outer = about("c", "d", Term::Triple(&written_deep));
    let plainly = about("a", "b", Term::Triple(&written_outer));
    assert_eq!(built, plainly);
    assert_ne!(built, about("a", "b", Term::Triple(&outer)));

    let nested = |stated: Triple<'_>| {
        let around = about("s", "q", stated.object);
        let graph = [stated, about("r", "p", Term::Triple(&around))];
        let done = complete(Profile::Rdfs, &graph);
        (written(&done), done.report.closure)
    };
    let (held, closure) = nested(built);
    assert_eq!((held.clone(), closure), nested(plainly));
    // The node of the inner triple term stands two levels down.
    assert_eq!(
        held.iter()
            .filter(|line| line.starts_with("r p <<s q <<c d _:"))
            .count(),
        1
    );
}

/// INVARIANT: the predicate of a triple term is a property, and a triple term
/// states no triple. Under RDF `rdfD2` types the predicate as a property. Under
/// RDFS `rdfs4` types the three parts as resources, and a domain of the
/// predicate types the subject only once the graph states that triple.
#[test]
fn a_predicate_inside_a_triple_term_is_a_property_and_states_no_triple() {
    let inner = about("s", "q", Term::Iri("o"));
    let around = about("r", "p", Term::Triple(&inner));
    let rdf = written(&complete(Profile::Rdf, &[around]));
    assert!(rdf.contains("q rdf:type rdf:Property"), "{rdf:?}");
    assert!(
        !rdf.contains("s q o"),
        "a triple term states no triple: {rdf:?}"
    );
    assert!(!rdf.contains("s rdf:type rdfs:Resource"));

    let rdfs = written(&complete(Profile::Rdfs, &[around]));
    for part in ["s", "q", "o"] {
        assert!(
            rdfs.contains(&format!("{part} rdf:type rdfs:Resource")),
            "{part} is a resource: {rdfs:?}"
        );
    }
    assert!(rdfs.contains("q rdf:type rdf:Property"));

    let domain = about(
        "q",
        "http://www.w3.org/2000/01/rdf-schema#domain",
        Term::Iri("C"),
    );
    let open = written(&complete(Profile::Rdfs, &[around, domain]));
    assert!(!open.contains("s rdf:type C"), "{open:?}");
    let stated = about("s", "q", Term::Iri("o"));
    let closed = written(&complete(Profile::Rdfs, &[around, domain, stated]));
    assert!(closed.contains("s rdf:type C"), "{closed:?}");
}

/// INVARIANT: the output follows the content of a graph and not its order,
/// when the rules build triple terms.
#[test]
fn the_order_of_a_graph_changes_no_built_triple_term() {
    let inner = about("c", "d", Term::Literal(plain("x")));
    let outer = about("e", "f", Term::Triple(&inner));
    let [one, two, three] = [
        about("a", "p", Term::Triple(&outer)),
        about("b", "p", Term::Triple(&inner)),
        about("c", "p", Term::Literal(plain("x"))),
    ];
    let first = complete(Profile::Rdfs, &[one, two, three]);
    for graph in [[three, two, one], [two, one, three], [three, one, two]] {
        let other = complete(Profile::Rdfs, &graph);
        assert_eq!(first.triples, other.triples);
        assert_eq!(first.report.closure, other.report.closure);
        assert_eq!(first.report.tally, other.report.tally);
    }
}

/// COUNTEREXAMPLE: the checker refuses a triple term that no firing builds,
/// with a row that names it, and one whose predicate is another constant of
/// the graph. Each part of both is a value of the evidence, so a check that
/// the parts are known would accept them.
#[test]
fn a_built_triple_term_without_support_or_with_another_predicate_is_refused() {
    let inner = about("c", "d", Term::Literal(plain("x")));
    let graph = [about("a", "b", Term::Triple(&inner))];
    let another = |chase: &Chase| {
        // The predicate of the triple that holds with the built triple term.
        let rows = chase.tables.iter().flat_map(|table| &table.rows);
        let mut held = rows.filter_map(|row| match *row.values {
            [Constant(_), Constant(predicate), Quoted(0)] => Some(predicate),
            _ => None,
        });
        Constant(held.next().expect("a triple of the built triple term"))
    };
    let unsupported = forged(Profile::Rdf, &graph, |_, chase| {
        let [subject, _, node] = chase.quoted[0];
        assert!(matches!(node, Witness(_)));
        let mut quoted = chase.quoted.to_vec();
        quoted.push([subject, another(chase), node]);
        chase.quoted = quoted.into();
        let holds = |row: &[Value]| matches!(row, [_, _, Quoted(0)]);
        let mut tables = chase.tables.iter_mut();
        let table = tables.find(|table| table.rows.iter().any(|row| holds(&row.values)));
        let table = table.expect("the triples");
        let mut rows = table.rows.to_vec();
        let mut row = rows.iter().find(|row| holds(&row.values)).cloned();
        row.as_mut().expect("the triple").values[2] = Quoted(1);
        rows.extend(row);
        table.rows = rows.into();
    });
    assert_eq!(
        unsupported,
        Mismatch::Chase(ChaseFault::Unbuilt { quoted: 1 })
    );
    let changed = forged(Profile::Rdf, &graph, |_, chase| {
        chase.quoted[0][1] = another(chase);
    });
    assert!(matches!(
        changed,
        Mismatch::Chase(ChaseFault::Unnamed { .. })
    ));
}
