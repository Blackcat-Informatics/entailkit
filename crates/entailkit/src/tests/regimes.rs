// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Materialization under the entailment regimes, through the public entry
//! points.
//!
//! A graph is written as lines of three words. A word is a prefixed name of
//! the RDF or RDFS vocabulary, a blank node `_:label`, a literal `"text"`
//! or any other text, which is an identifier as it stands.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::{format, vec};

use entailkit_core::Quantity;
use entailkit_entailment::Program;
use entailkit_evidence::source_identity;
use entailkit_session::CONTROL;

use crate::entailment::{Direction, GraphFault, Literal, Profile, Rule, Term, Triple, Withheld};
use crate::{
    Cancellation, Cause, Charge, Chase, ChaseFault, ChaseStep, Completeness, ContractError,
    Criterion, Engine, Evaluation, Grounds, HostGrant, Information, Input, Kind, Materialized,
    Mismatch, Regime, ResourceEnvelope, ScopeGrant, Step, Stop, Uncertain, Unverified, Value,
};

mod datatypes;
#[cfg(feature = "construction-exercise")]
mod nested;
mod resumed;

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";

const WIDE: ResourceEnvelope = ResourceEnvelope {
    source_units: 1 << 16,
    expanded_occurrences: 1 << 16,
    steps: 1 << 20,
    ..ResourceEnvelope::UNBOUNDED
};

/// A host that grants the wide ceilings and every scope.
const GRANT: HostGrant = HostGrant {
    resource: WIDE,
    scopes: ScopeGrant::Any,
};

fn full(word: &str) -> String {
    match (word.strip_prefix("rdf:"), word.strip_prefix("rdfs:")) {
        (Some(name), _) => format!("{RDF}{name}"),
        (_, Some(name)) => format!("{RDFS}{name}"),
        _ => word.into(),
    }
}

/// A graph with the text its triples borrow.
struct Graph(Vec<[String; 3]>);

impl Graph {
    fn new<'t>(lines: impl IntoIterator<Item = &'t str>) -> Self {
        let read = |line: &str| {
            let words: Vec<String> = line.split(' ').map(full).collect();
            words.try_into().expect("a line has three words")
        };
        Self(lines.into_iter().map(read).collect())
    }

    fn triples(&self) -> Vec<Triple<'_>> {
        self.0.iter().map(read).collect()
    }
}

fn read([subject, predicate, object]: &[String; 3]) -> Triple<'_> {
    Triple {
        subject: term(subject),
        predicate,
        object: term(object),
    }
}

fn term(word: &str) -> Term<'_> {
    if let Some(label) = word.strip_prefix("_:") {
        return Term::Blank(label);
    }
    match word
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        Some(lexical) => Term::Literal(plain(lexical)),
        None => Term::Iri(word),
    }
}

const fn plain(lexical: &str) -> Literal<'_> {
    Literal {
        lexical,
        datatype: XSD_STRING,
        language: None,
        direction: None,
    }
}

/// A triple as a line of a graph.
fn line(triple: &Triple<'_>) -> String {
    let word = |term: Term<'_>| match term {
        Term::Iri(iri) => iri.replace(RDFS, "rdfs:").replace(RDF, "rdf:"),
        Term::Blank(label) => format!("_:{label}"),
        Term::Literal(literal) => format!("\"{}\"", literal.lexical),
        Term::Triple(inner) => format!("<<{}>>", line(inner)),
        #[cfg(feature = "construction-exercise")]
        Term::Built(built) => format!("<<{}>>", line(&built.triple())),
    };
    let predicate = word(Term::Iri(triple.predicate));
    format!(
        "{} {predicate} {}",
        word(triple.subject),
        word(triple.object)
    )
}

fn capped<'g, 'a>(profile: Profile, graph: &'g [Triple<'a>], steps: u64) -> Materialized<'g, 'a> {
    let resource = ResourceEnvelope { steps, ..WIDE };
    Engine::new(GRANT).materialize(graph, &Regime { profile, resource }, &Cancellation::new())
}

/// Materializes a graph to its end and checks that the report accounts for
/// each triple of the output. A complete run keeps no borrow of the graph.
fn complete<'a>(profile: Profile, graph: &[Triple<'a>]) -> Materialized<'a, 'a> {
    let done = capped(profile, graph, WIDE.steps);
    let report = &done.report;
    assert_eq!(report.input, Input::Valid);
    assert_eq!(report.evaluation, Evaluation::Completed);
    let fragment = profile.fragment();
    assert_eq!(report.completeness, Completeness::Complete { fragment });
    assert_eq!(report.information, Information::NotEvaluated);
    let tally = report.tally.as_ref().expect("a complete run has counts");
    let concluded: u64 = tally.fired.iter().map(|fired| fired.concluded).sum();
    let held = tally.graph + tally.axioms + concluded - tally.withheld.total();
    let triples = done.triples.as_ref().expect("a complete run has triples");
    assert_eq!(triples.len() as u64, held);
    let certificate = done.certificate.as_ref().expect("with evidence");
    assert!(Engine::new(GRANT).verify_closure(certificate).is_ok());
    let blanks = |triples: &mut dyn Iterator<Item = Triple<'_>>| {
        let mut labels = BTreeSet::new();
        triples.for_each(|triple| label(&triple, &mut labels));
        labels
    };
    let stated = blanks(&mut graph.iter().copied());
    let held = blanks(&mut triples.iter());
    let created: u64 = tally.fired.iter().map(|fired| fired.created).sum();
    assert_eq!(held.difference(&stated).count() as u64, created);
    assert!(stated.is_subset(&held));
    assert!(done.continuation.is_none());
    Materialized {
        continuation: None,
        triples: done.triples,
        certificate: done.certificate,
        report: done.report,
    }
}

/// Adds the labels of a triple and of the triple terms inside it.
fn label(triple: &Triple<'_>, labels: &mut BTreeSet<String>) {
    for term in [triple.subject, triple.object] {
        match term {
            Term::Blank(name) => {
                labels.insert(name.to_string());
            }
            Term::Triple(inner) => label(inner, labels),
            #[cfg(feature = "construction-exercise")]
            Term::Built(built) => label(&built.triple(), labels),
            Term::Iri(_) | Term::Literal(_) => {}
        }
    }
}

/// The output of a materialization of some lines, as lines.
fn closure(profile: Profile, lines: &[&str]) -> BTreeSet<String> {
    let graph = Graph::new(lines.iter().copied());
    let done = complete(profile, &graph.triples());
    let held = written(&done);
    let listed = done.triples.map(|triples| triples.len());
    assert_eq!(Some(held.len()), listed, "no triple is listed twice");
    held
}

/// The output of a complete materialization, as lines.
fn written(done: &Materialized<'_, '_>) -> BTreeSet<String> {
    let triples = done.triples.as_ref().expect("a complete run has triples");
    triples.iter().map(|triple| line(&triple)).collect()
}

/// A triple `r p <<( inner )>>`.
const fn quoting<'a>(inner: &'a Triple<'a>) -> Triple<'a> {
    Triple {
        subject: Term::Iri("r"),
        predicate: "p",
        object: Term::Triple(inner),
    }
}

/// Whether a line of an output is about a blank node that a rule created.
fn created(line: &str) -> bool {
    line.contains("_:ek")
}

/// The lines about no created node.
fn known(lines: BTreeSet<String>) -> BTreeSet<String> {
    lines.into_iter().filter(|line| !created(line)).collect()
}

/// The lines about no created node whose subject is no term of the RDF or
/// RDFS vocabulary.
fn own(lines: BTreeSet<String>) -> BTreeSet<String> {
    let lines = known(lines);
    let outside = |line: &String| !line.starts_with("rdf") && !line.starts_with("http");
    lines.into_iter().filter(outside).collect()
}

fn lines<'t>(lines: impl IntoIterator<Item = &'t str>) -> BTreeSet<String> {
    lines.into_iter().map(ToString::to_string).collect()
}

fn withheld(done: &Materialized<'_, '_>) -> Withheld {
    done.report.tally.as_ref().expect("counts").withheld
}

/// The rules that concluded something, with their counts.
fn fired(done: &Materialized<'_, '_>) -> Vec<(Rule, u64)> {
    let tally = done.report.tally.as_ref().expect("counts");
    let fired = tally.fired.iter().filter(|fired| fired.concluded > 0);
    fired.map(|fired| (fired.rule, fired.concluded)).collect()
}

/// The rules that created a node, with the number of nodes.
fn creating(done: &Materialized<'_, '_>) -> Vec<(Rule, u64)> {
    let tally = done.report.tally.as_ref().expect("counts");
    let fired = tally.fired.iter().filter(|fired| fired.created > 0);
    fired.map(|fired| (fired.rule, fired.created)).collect()
}

/// Each rule of RDFS with premises that let it fire and what it concludes.
const CASES: [(Rule, &[&str], &[&str]); 13] = [
    (Rule::RdfD2, &["a p b"], &["p rdf:type rdf:Property"]),
    (
        Rule::Rdfs2,
        &["p rdfs:domain C", "a p b"],
        &["a rdf:type C"],
    ),
    (Rule::Rdfs3, &["p rdfs:range C", "a p b"], &["b rdf:type C"]),
    (
        Rule::Rdfs4,
        &["a p b"],
        &[
            "a rdf:type rdfs:Resource",
            "p rdf:type rdfs:Resource",
            "b rdf:type rdfs:Resource",
        ],
    ),
    (
        Rule::Rdfs5,
        &["p rdfs:subPropertyOf q", "q rdfs:subPropertyOf r"],
        &["p rdfs:subPropertyOf r"],
    ),
    (
        Rule::Rdfs6,
        &["p rdf:type rdf:Property"],
        &["p rdfs:subPropertyOf p"],
    ),
    (
        Rule::Rdfs7,
        &["p rdfs:subPropertyOf q", "a p b"],
        &["a q b"],
    ),
    (
        Rule::Rdfs8,
        &["C rdf:type rdfs:Class"],
        &["C rdfs:subClassOf rdfs:Resource"],
    ),
    (
        Rule::Rdfs9,
        &["C rdfs:subClassOf D", "a rdf:type C"],
        &["a rdf:type D"],
    ),
    (
        Rule::Rdfs10,
        &["C rdf:type rdfs:Class"],
        &["C rdfs:subClassOf C"],
    ),
    (
        Rule::Rdfs11,
        &["C rdfs:subClassOf D", "D rdfs:subClassOf E"],
        &["C rdfs:subClassOf E"],
    ),
    (
        Rule::Rdfs12,
        &["p rdf:type rdfs:ContainerMembershipProperty"],
        &["p rdfs:subPropertyOf rdfs:member"],
    ),
    (
        Rule::Rdfs13,
        &["d rdf:type rdfs:Datatype"],
        &["d rdfs:subClassOf rdfs:Literal"],
    ),
];

/// INVARIANT: every rule of RDFS that has a premise fires on a minimal
/// graph and does not fire with any one premise removed. A rule of the
/// selection of six is the only one that adds a triple there, and the graph
/// is its own closure with a premise removed.
#[test]
fn each_rule_fires_on_its_premises_and_not_without_one() {
    for (rule, premises, conclusions) in CASES {
        let held = closure(Profile::Rdfs, premises);
        assert!(
            lines(conclusions.iter().copied()).is_subset(&held),
            "{rule}"
        );
        let six = Profile::RdfsSix.rules().contains(&rule);
        if six {
            let mut expected = lines(premises.iter().copied());
            expected.extend(lines(conclusions.iter().copied()));
            assert_eq!(closure(Profile::RdfsSix, premises), expected, "{rule}");
            let graph = Graph::new(premises.iter().copied());
            let done = complete(Profile::RdfsSix, &graph.triples());
            assert_eq!(fired(&done), [(rule, 1)]);
        }
        for removed in 0..premises.len() {
            let mut fewer = premises.to_vec();
            fewer.remove(removed);
            let held = closure(Profile::Rdfs, &fewer);
            for conclusion in conclusions {
                assert!(!held.contains(*conclusion), "{rule} without {removed}");
            }
            if six {
                assert_eq!(closure(Profile::RdfsSix, &fewer), lines(fewer));
            }
        }
    }
}

/// BOUNDARY: `rdfs1` has no premise. It types the three recognized
/// datatypes over the empty graph under RDFS and no other profile runs it.
#[test]
fn the_rule_with_no_premise_holds_over_the_empty_graph() {
    let typed = [
        "http://www.w3.org/2001/XMLSchema#string rdf:type rdfs:Datatype",
        "rdf:dirLangString rdf:type rdfs:Datatype",
        "rdf:langString rdf:type rdfs:Datatype",
    ];
    let datatypes = |held: BTreeSet<String>| -> Vec<String> {
        let typed = held.into_iter();
        typed
            .filter(|line| line.ends_with("rdf:type rdfs:Datatype"))
            .collect()
    };
    assert_eq!(datatypes(closure(Profile::Rdfs, &[])), typed);
    for profile in [Profile::Simple, Profile::Rdf, Profile::RdfsSix] {
        assert_eq!(datatypes(closure(profile, &[])), [""; 0]);
    }
}

/// COUNTEREXAMPLE: the selection of six gives exactly its own closure. An
/// implementation that ran RDFS and labelled it would type `a` as a
/// resource and add the axioms.
#[test]
fn the_six_rules_run_and_no_other_rule_does() {
    let stated = [
        "p rdfs:subPropertyOf q",
        "q rdfs:domain C",
        "C rdfs:subClassOf D",
        "a p b",
    ];
    let mut expected = lines(stated);
    expected.extend(lines(["a q b", "a rdf:type C", "a rdf:type D"]));
    assert_eq!(closure(Profile::RdfsSix, &stated), expected);

    let graph = Graph::new(stated);
    let done = complete(Profile::RdfsSix, &graph.triples());
    let tally = done.report.tally.as_ref().expect("counts");
    assert_eq!((tally.graph, tally.axioms), (4, 0));
    let ran: Vec<&str> = tally.fired.iter().map(|fired| fired.rule.id()).collect();
    assert_eq!(ran, ["rdfs2", "rdfs3", "rdfs5", "rdfs7", "rdfs9", "rdfs11"]);
    assert_eq!(
        fired(&done),
        [(Rule::Rdfs2, 1), (Rule::Rdfs7, 1), (Rule::Rdfs9, 1)]
    );
    assert!(done.report.unrun.contains(&Rule::Rdfs4));
    assert!(closure(Profile::Rdfs, &stated).contains("a rdf:type rdfs:Resource"));
}

/// INVARIANT: the closure under simple entailment is the graph. Blank nodes
/// keep their labels, a repeated triple is listed once, and terms that
/// differ in kind, lexical form, datatype, language or direction stay apart.
/// Only the language tag compares without regard to ASCII case.
#[test]
fn simple_entailment_adds_and_renames_nothing() {
    let quoted = Triple {
        subject: Term::Blank("x"),
        predicate: "p",
        object: Term::Literal(plain("x")),
    };
    let language = full("rdf:langString");
    let directed = full("rdf:dirLangString");
    let english = tagged(&language, "en");
    let objects = [
        Term::Iri("x"),
        Term::Blank("x"),
        Term::Literal(plain("x")),
        Term::Literal(Literal {
            datatype: "other",
            ..plain("x")
        }),
        Term::Literal(english),
        Term::Literal(tagged(&language, "EN")),
        Term::Literal(tagged(&language, "fr")),
        Term::Literal(Literal {
            lexical: "X",
            ..english
        }),
        Term::Literal(Literal {
            direction: Some(Direction::LeftToRight),
            ..tagged(&directed, "en")
        }),
        Term::Literal(Literal {
            direction: Some(Direction::RightToLeft),
            ..tagged(&directed, "en")
        }),
        Term::Triple(&quoted),
        Term::Iri("x"),
    ];
    let stated = |object| Triple {
        subject: Term::Blank("x"),
        predicate: "p",
        object,
    };
    let graph: Vec<_> = objects.into_iter().map(stated).collect();
    let done = complete(Profile::Simple, &graph);
    let triples = done.triples.as_ref().expect("a complete run has triples");
    assert_eq!(triples.len(), 10);
    assert!(
        graph
            .iter()
            .all(|stated| triples.iter().any(|held| held == *stated))
    );
    assert_eq!(fired(&done), []);
    assert_eq!(done.report.unrun, []);
}

/// A range gives a literal the type `rdfs:Datatype`. The class it denotes
/// then lies below `rdfs:Literal`, even when the second premise spells the
/// same language tag in another case.
#[test]
fn rdfs_joins_language_tags_without_regard_to_ascii_case() {
    let vocabulary = Graph::new([
        "p rdfs:range rdfs:Datatype",
        "a rdf:type C",
        "a rdf:type rdfs:Literal",
    ]);
    let [ranged, typed, joined] = vocabulary.triples()[..] else {
        panic!("three triples are read");
    };
    let datatype = full("rdf:langString");
    let class = |language| Term::Literal(tagged(&datatype, language));
    let run = |language| {
        let graph = [
            ranged,
            Triple {
                subject: Term::Blank("x"),
                predicate: "p",
                object: class("en"),
            },
            Triple {
                object: class(language),
                ..typed
            },
        ];
        let done = complete(Profile::Rdfs, &graph);
        let triples = done.triples.expect("a complete run has triples");
        let joins = triples.iter().any(|held| held == joined);
        (joins, done.report)
    };
    let (joins, report) = run("en");
    assert!(joins);
    assert_eq!(run("EN"), (true, report));
    assert!(!run("fr").0);
}

/// A tag inside a triple term participates in the identity of the whole
/// term. The spelling returned to the caller is independent of input order.
#[test]
fn a_nested_language_tag_has_one_identity_and_a_stable_spelling() {
    let datatype = full("rdf:langString");
    let inner = |language| Triple {
        subject: Term::Iri("s"),
        predicate: "p",
        object: Term::Literal(tagged(&datatype, language)),
    };
    let (first, second) = (inner("en-CA"), inner("EN-ca"));
    let (left, right) = (quoting(&first), quoting(&second));
    assert_eq!(left, right);
    for graph in [[left, right], [right, left]] {
        let done = complete(Profile::Simple, &graph);
        let triples = done.triples.expect("the graph is complete");
        assert_eq!(triples.len(), 1);
        let Some(Term::Triple(nested)) = triples.iter().next().map(|triple| triple.object) else {
            panic!("the object is a triple term");
        };
        let Term::Literal(literal) = nested.object else {
            panic!("the nested object is a literal");
        };
        assert_eq!(literal.language, Some("EN-ca"));
    }
}

/// BOUNDARY: a program holds the axioms of the `rdf:_n` the graph names and
/// no other, wherever the graph names it, and the report lists them. A name
/// that is no `rdf:_n` has none.
#[test]
fn only_the_members_the_graph_names_have_axioms() {
    let stated = ["rdf:_7 p b", "a p rdf:_07", "a p rdf:_0", "a p rdf:_"];
    let graph = Graph::new(stated);
    let done = complete(Profile::Rdf, &graph.triples());
    assert_eq!(done.report.members, [format!("{RDF}_7")]);
    assert_eq!(done.report.unrun, []);
    let tally = done.report.tally.as_ref().expect("counts");
    assert_eq!((tally.graph, tally.axioms), (4, 10));
    assert_eq!(fired(&done), [(Rule::RdfD1a, 3), (Rule::RdfD2, 1)]);

    let mut expected = lines(stated);
    expected.extend(lines([
        "rdf:_7 rdf:type rdf:Property",
        "p rdf:type rdf:Property",
        "rdf:type rdf:type rdf:Property",
        "rdf:subject rdf:type rdf:Property",
        "rdf:predicate rdf:type rdf:Property",
        "rdf:object rdf:type rdf:Property",
        "rdf:reifies rdf:type rdf:Property",
        "rdf:first rdf:type rdf:Property",
        "rdf:rest rdf:type rdf:Property",
        "rdf:value rdf:type rdf:Property",
        "rdf:nil rdf:type rdf:List",
    ]));
    assert_eq!(known(closure(Profile::Rdf, &stated)), expected);

    let inner = Triple {
        subject: Term::Iri("a"),
        predicate: "p",
        object: Term::Iri("http://www.w3.org/1999/02/22-rdf-syntax-ns#_8"),
    };
    let nested = [Triple {
        subject: Term::Blank("r"),
        predicate: "p",
        object: Term::Triple(&inner),
    }];
    let done = complete(Profile::Rdfs, &nested);
    assert_eq!(done.report.members, [format!("{RDF}_8")]);
    assert!(written(&done).contains("rdf:_8 rdfs:subPropertyOf rdfs:member"));
}

/// BOUNDARY: an `rdf:_n` that is only a predicate has its axioms, in a
/// triple of the graph and in a triple term. The predicate of a triple term
/// relates nothing. A triple that names no `rdf:_n` can rest on the axioms
/// of one, so it is left out when the graph names none.
#[test]
fn a_member_that_is_only_a_predicate_has_axioms() {
    let graph = Graph::new(["a rdf:_3 b"]);
    let done = complete(Profile::Rdfs, &graph.triples());
    assert_eq!(done.report.members, [format!("{RDF}_3")]);
    let held = closure(Profile::Rdfs, &["a rdf:_3 b"]);
    assert!(held.contains("rdf:_3 rdf:type rdfs:ContainerMembershipProperty"));
    assert!(held.contains("a rdfs:member b"));

    let member = format!("{RDF}_4");
    let inner = Triple {
        subject: Term::Iri("a"),
        predicate: &member,
        object: Term::Iri("b"),
    };
    let done = complete(Profile::Rdfs, &[quoting(&inner)]);
    assert_eq!(done.report.members, [member.as_str()]);
    let held = written(&done);
    assert!(held.contains("rdf:_4 rdf:type rdfs:ContainerMembershipProperty"));
    assert!(!held.contains("a rdfs:member b"));

    let ranged = "rdf:type rdfs:range K";
    let rested = "rdfs:ContainerMembershipProperty rdf:type K";
    assert!(!closure(Profile::Rdfs, &[ranged]).contains(rested));
    assert!(closure(Profile::Rdfs, &[ranged, "a rdf:_3 b"]).contains(rested));
}

/// COUNTEREXAMPLE: a triple term states no triple. The closure types the terms
/// inside it at every depth, and holds neither the inner triple nor what rests
/// on it. A domain of the inner predicate gives the inner subject its type
/// only when the graph states the inner triple. An implementation that added
/// the inner triple in order to type its terms would give it at once.
#[test]
fn the_terms_inside_a_triple_term_have_types_and_state_no_triple() {
    let schema = Graph::new(["q rdfs:domain C", "s q o"]);
    let [domain, stated] = schema.triples()[..] else {
        panic!("two triples are read");
    };
    let deepest = Triple {
        subject: Term::Iri("s"),
        predicate: "q",
        object: Term::Iri("o"),
    };
    let nested = Triple {
        subject: Term::Blank("m"),
        predicate: "says",
        object: Term::Triple(&deepest),
    };
    let typed = "s rdf:type C";
    for quoted in [quoting(&deepest), quoting(&nested)] {
        let held = written(&complete(Profile::Rdf, &[quoted, domain]));
        assert!(held.contains("q rdf:type rdf:Property"));
        assert!(!held.contains("s rdf:type rdfs:Resource"));
        let held = written(&complete(Profile::Rdfs, &[quoted, domain]));
        for term in ["s", "q", "o"] {
            assert!(held.contains(&format!("{term} rdf:type rdfs:Resource")));
        }
        assert!(!held.contains("s q o") && !held.contains(typed));
        let held = written(&complete(Profile::Rdfs, &[quoted, domain, stated]));
        assert!(held.contains(typed));
    }
    let held = written(&complete(Profile::Rdfs, &[quoting(&nested)]));
    assert!(held.contains("_:m rdf:type rdfs:Resource"));
    assert!(held.contains("says rdf:type rdf:Property"));
}

/// BOUNDARY: a graph that is inconsistent has the closure of the rules, and a
/// triple term adds the types of its terms alone. A run over either is
/// complete for a fragment that names the bounds.
#[test]
fn the_fragment_names_what_the_closure_leaves_out() {
    let fragment = |done: &Materialized<'_, '_>| match done.report.completeness {
        Completeness::Complete { fragment } => fragment,
        other => panic!("the run is complete: {other:?}"),
    };
    let inner = Triple {
        subject: Term::Iri("s"),
        predicate: "q",
        object: Term::Iri("o"),
    };
    let outer = [
        "r p <<s q o>>",
        "r rdf:type rdfs:Resource",
        "p rdf:type rdfs:Resource",
        "p rdf:type rdf:Property",
        "p rdfs:subPropertyOf p",
        "q rdf:type rdf:Property",
        "q rdf:type rdfs:Resource",
        "q rdfs:subPropertyOf q",
        "s rdf:type rdfs:Resource",
        "o rdf:type rdfs:Resource",
    ];
    let (range, tagged) = (full("rdfs:range"), full("rdf:langString"));
    let clash = [
        Triple {
            subject: Term::Iri("p"),
            predicate: &range,
            object: Term::Iri(XSD_STRING),
        },
        Triple {
            subject: Term::Iri("a"),
            predicate: "p",
            object: Term::Literal(Literal {
                datatype: &tagged,
                language: Some("en"),
                ..plain("x")
            }),
        },
    ];
    for (profile, expected) in [
        (Profile::Rdf, lines([outer[0], outer[3], outer[5]])),
        (Profile::Rdfs, lines(outer)),
    ] {
        let done = complete(profile, &[quoting(&inner)]);
        assert_eq!(own(written(&done)), expected);
        for done in [done, complete(profile, &clash)] {
            let named = fragment(&done);
            assert!(!named.contains("no rule applied"));
            assert!(named.contains("no check that the graph is consistent"));
        }
    }
}

/// COUNTEREXAMPLE: a range declared onto a literal gives a conclusion with
/// a literal subject. It is left out and counted, and what rests on it is
/// kept: an implementation that dropped it before the fixpoint would lose
/// `C rdf:type K`.
#[test]
fn a_conclusion_rdf_cannot_state_is_withheld_and_counted() {
    let stated = ["p rdfs:range C", "a p \"x\""];
    let graph = Graph::new(stated);
    let done = complete(Profile::RdfsSix, &graph.triples());
    let one = Withheld {
        literal_subject: 1,
        ..Withheld::default()
    };
    assert_eq!(withheld(&done), one);
    assert_eq!(fired(&done), [(Rule::Rdfs3, 1)]);
    assert_eq!(closure(Profile::RdfsSix, &stated), lines(stated));

    let onward = [stated[0], stated[1], "rdf:type rdfs:range K"];
    let mut expected = lines(onward);
    expected.extend(lines(["C rdf:type K", "K rdf:type K"]));
    assert_eq!(closure(Profile::RdfsSix, &onward), expected);

    let graph = Graph::new(["p rdfs:subPropertyOf _:q", "a p b"]);
    let done = complete(Profile::RdfsSix, &graph.triples());
    assert_eq!(withheld(&done).predicate, 1);
    assert_eq!(withheld(&done).total(), 1);

    let inner = Triple {
        subject: Term::Iri("a"),
        predicate: "p",
        object: Term::Iri("b"),
    };
    let ranged = Graph::new(["says rdfs:range C"]);
    let mut graph = ranged.triples();
    graph.push(Triple {
        subject: Term::Iri("r"),
        predicate: "says",
        object: Term::Triple(&inner),
    });
    let done = complete(Profile::RdfsSix, &graph);
    assert_eq!(withheld(&done).triple_term_subject, 1);
    assert_eq!(withheld(&done).total(), 1);
}

/// INVARIANT: a cycle of subclasses and a cycle of subproperties reach a
/// fixpoint, and each member of a cycle is below every member.
#[test]
fn cycles_end_with_their_closure() {
    let stated = [
        "A rdfs:subClassOf B",
        "B rdfs:subClassOf A",
        "a rdf:type A",
        "p rdfs:subPropertyOf q",
        "q rdfs:subPropertyOf p",
        "a p b",
    ];
    let mut expected = lines(stated);
    expected.extend(lines([
        "A rdfs:subClassOf A",
        "B rdfs:subClassOf B",
        "a rdf:type B",
        "p rdfs:subPropertyOf p",
        "q rdfs:subPropertyOf q",
        "a q b",
    ]));
    assert_eq!(closure(Profile::RdfsSix, &stated), expected);
}

/// INVARIANT: RDFS gives the terms of a graph exactly these triples. The
/// class typing and the reflexive subclass triples follow only through the
/// axioms on the domain and the range of `rdfs:subClassOf`.
#[test]
fn rdfs_gives_the_terms_of_a_graph_their_whole_closure() {
    let held = own(closure(
        Profile::Rdfs,
        &["C rdfs:subClassOf D", "a rdf:type C"],
    ));
    let expected = lines([
        "C rdfs:subClassOf D",
        "C rdfs:subClassOf C",
        "C rdfs:subClassOf rdfs:Resource",
        "C rdf:type rdfs:Class",
        "C rdf:type rdfs:Resource",
        "D rdfs:subClassOf D",
        "D rdfs:subClassOf rdfs:Resource",
        "D rdf:type rdfs:Class",
        "D rdf:type rdfs:Resource",
        "a rdf:type C",
        "a rdf:type D",
        "a rdf:type rdfs:Resource",
    ]);
    assert_eq!(held, expected);
    assert_eq!(Profile::Rdfs.unrun(), []);
}

/// INVARIANT: the output with its labels, the identities and the counts
/// follow the content of a graph. They are the same for every order of a
/// graph whose literal and triple term each have a node.
#[test]
fn the_order_of_a_graph_changes_nothing() {
    let graph = Graph::new(["p rdfs:range C", "a p \"x\"", "rdf:_1 p _:b"]);
    let inner = Triple {
        subject: Term::Blank("b"),
        predicate: "p",
        object: Term::Iri("a"),
    };
    let mut triples = graph.triples();
    triples.push(quoting(&inner));
    let first = complete(Profile::Rdfs, &triples);
    let snapshot = |done: &Materialized<'_, '_>| done.report.run.and_then(|run| run.snapshot);
    let same = |triples: &[Triple<'_>]| {
        let other = complete(Profile::Rdfs, triples);
        assert_eq!(first.triples, other.triples);
        assert_eq!(first.report.tally, other.report.tally);
        assert_eq!(first.report.closure, other.report.closure);
        assert_eq!(first.report.members, other.report.members);
        assert_eq!(snapshot(&first), snapshot(&other));
    };
    // Each number below 24 names one order: its digits say which of the
    // triples that remain comes next.
    for order in 0..24_usize {
        let mut left = triples.clone();
        let mut turned = Vec::new();
        for (count, digit) in [(4, order / 6), (3, order / 2), (2, order), (1, 0)] {
            turned.push(left.remove(digit % count));
        }
        same(&turned);
    }
}

/// The identities of the contracts of RDF and RDFS. A build that puts created
/// nodes inside triple terms states more clauses.
#[cfg(not(feature = "construction-exercise"))]
const CONTRACTS: [&str; 2] = [
    "4137d5ca31516da6fe0834c1d8672b921300a8f26896f810b10c013ddcc58868",
    "3850afc002fcd61d88c6c5d4131a00035074c8331ce4cd549b8ea8fae9254d53",
];
#[cfg(feature = "construction-exercise")]
const CONTRACTS: [&str; 2] = [
    "738de5e22effdeb59ca3de064446776455cd6653dfe7ca754e91c3b94fe2c559",
    "84b8fae50f42528170f517b9d0686ae21b8ae76fcc8115fcd3cb55e6e64bda6a",
];

/// INVARIANT: the identity of a rule contract tells the profiles apart and
/// is stable. Results a host stored name it, so a change of a rule table is
/// a change of this value.
#[test]
fn the_identity_of_a_rule_contract_is_stable() {
    let known = [
        (
            Profile::Simple,
            "f5294a813795a154231006ba4d74487a0b06b200fd7f20ba6fcc3027d0654a26",
        ),
        (Profile::Rdf, CONTRACTS[0]),
        (Profile::Rdfs, CONTRACTS[1]),
        (
            Profile::RdfsSix,
            "05beec420ca330704338cbd513be3a1a97f773ad56f9ac79a530bbbab625e254",
        ),
        (
            Profile::D,
            "b155baf75494a3a8043eb23832ce04923b6fc134fbe8afb1f64c714286298f7d",
        ),
    ];
    let found = Profile::ALL.map(|profile| (profile, profile.identity().to_string()));
    assert_eq!(
        found,
        known.map(|(profile, pin)| (profile, pin.to_string()))
    );
}

/// BOUNDARY: a materialization of an empty graph with the control space
/// alone, or less, reports its stop with the identity of the rules under
/// every profile. A ceiling below the control space takes no step, and the
/// peak is the control space. The test reads the account and not the
/// allocator, because a counting allocator is unsafe code: a request that no
/// code states to the account does not show here.
#[test]
fn a_stop_at_the_control_space_names_the_rules() {
    let engine = Engine::new(GRANT);
    for profile in Profile::ALL {
        for memory in [0, CONTROL - 1, CONTROL] {
            let resource = ResourceEnvelope { memory, ..WIDE };
            let regime = Regime { profile, resource };
            let report = engine
                .materialize(&[], &regime, &Cancellation::new())
                .report;
            let Evaluation::Stopped(stop) = report.evaluation else {
                panic!("a materialization needs more than the control space");
            };
            assert_eq!(stop.quantity(), Some(Quantity::Memory));
            assert_eq!(report.rules, profile.identity());
            let run = report.run.unwrap();
            assert_eq!(run.peak.of(Quantity::Memory), CONTROL);
            assert!(memory == CONTROL || run.spend.total() == 0);
        }
    }
}

/// INVARIANT: a profile with no rule that creates a node takes the same
/// steps, by charge, and gives the same identities over a graph with a
/// literal, a blank node and a triple term. A program that stated what the
/// other profiles need would take more steps to read and another snapshot.
#[test]
fn a_profile_that_creates_no_node_keeps_its_steps_and_identities() {
    let stated = Graph::new([
        "p rdfs:range C",
        "C rdfs:subClassOf D",
        "a p \"x\"",
        "_:b p a",
        "p rdfs:subPropertyOf _:q",
    ]);
    let inner = Triple {
        subject: Term::Blank("b"),
        predicate: "p",
        object: Term::Literal(plain("y")),
    };
    let mut graph = stated.triples();
    graph.push(quoting(&inner));
    let known = [
        (
            Profile::Simple,
            [171, 92, 90, 126, 30],
            [
                "03bb48c4fa963e39583798afdbfee41686fa170e66817e1bdf32c1f7f77aabeb",
                "28573284fd521c009cdac3d34ea244ebc046a15546b2639d2970ed89ab32a7aa",
            ],
        ),
        (
            Profile::RdfsSix,
            [519, 2634, 234, 1164, 75],
            [
                "5b0348c7787c9de85b912de108e707048de34b84fb4e0afb33a71103f5b01cbf",
                "78f4876481bc71b434305cb9252d2520dd4a3c0ed1ee7666fd104340a52ab621",
            ],
        ),
    ];
    for (profile, steps, identities) in known {
        let report = complete(profile, &graph).report;

        let run = report.run.expect("a run");
        let charges = [
            Charge::Reading,
            Charge::Search,
            Charge::Evidence,
            Charge::Checking,
            Charge::Output,
        ];
        assert_eq!(charges.map(|charge| run.spend.of(charge)), steps);
        assert_eq!(run.spend.total(), steps.iter().sum::<u64>());
        let found = [run.snapshot, report.closure].map(|found| found.expect("ended").to_string());
        assert_eq!(found, identities);
    }
}

/// The nodes that RDF creates over the graph of the test below, and the two
/// that RDFS creates besides.
const LABELS: [&str; 6] = [
    "_:ek3ac47b89cf89fa2b9ce565373f6a45957ee2a37cf7882e2c2ad524e2b56c0435",
    "_:ek3f8e5c1a1931424d15f1b5d8cc0da75389b569f431b939c44f3fa42e62618a0d",
    "_:ek7fb2a2fa7faf248b541d68739d5b15a729fcb696273e8163124dc2c72c6e89be",
    "_:ekc44bf8d1243f2b267772228d407f8fd31a417d3d9f3e9361aa829cf2e0df4e4d",
    "_:ekdb985e4f4d7f4314f7971fef847870c1aee341c0f86d7d04d785015e6d207696",
    "_:ekeadd85baef95936199068b32cf52dd8eaf75ab9233dd59c5922ec5bac0d2b740",
];

/// The node of the literal inside the triple term of that graph, in a build
/// that creates one.
#[cfg(not(feature = "construction-exercise"))]
const NESTED_LABELS: [&str; 0] = [];
#[cfg(feature = "construction-exercise")]
const NESTED_LABELS: [&str; 1] =
    ["_:ek7bf104a51d223598000268181b9e2f43a992638f20f79c5bab479fc3b2b503d2"];

/// The steps of a chase by charge, and the identities of its theory and its
/// closure.
type Chased = ([u64; 5], [&'static str; 2]);

/// Those of RDF and RDFS over that graph.
#[cfg(not(feature = "construction-exercise"))]
const CHASED: [Chased; 2] = [
    (
        [1211, 1293, 373, 1137, 116],
        [
            "60d16189e37ae5c05218c61c5fc139b8099c710fb2e79ccb3c09275334203380",
            "a02fb1f777492faadbc7590c7d4eaeaf67f77d50e5dc80ff683a4dcec02901fa",
        ],
    ),
    (
        [5255, 22926, 2371, 104_882, 1034],
        [
            "6ab35f8f1d932934438da2a5804d66af719693a2f416ea6e9d5c8e74047fc7d0",
            "e7eac64bf3cc434c535106f4f7bbe65dd408583847968930c5ac0182b497e015",
        ],
    ),
];
#[cfg(feature = "construction-exercise")]
const CHASED: [Chased; 2] = [
    (
        [1597, 2398, 469, 1689, 137],
        [
            "7221961d69c3a8ee6302b9c926b71e0c5e6dfce0150fd759a76bd65dbbb04364",
            "fbe5bf82829b073bd803523d3750608d835ae80da67a50ca994017fed10d9f03",
        ],
    ),
    (
        [5763, 28722, 2509, 111_213, 1075],
        [
            "fe768a7c2ed54ccaeb29209c063736d96dea8e6495daa13b158d0f5efae294c7",
            "4dbb54cdfba2b821b7a371af02253af763b5d4a06a0788d74edc361abcf8589a",
        ],
    ),
];

/// INVARIANT: an uninterrupted chase of a graph with literals and a triple
/// term takes the same steps, by charge, gives the same identities and
/// labels each node it creates alike. A ceiling that is never reached and a
/// continuation that is never used change none of them.
#[test]
fn a_chased_profile_keeps_its_steps_identities_and_labels() {
    let stated = Graph::new(["p rdfs:range C", "a p \"x\"", "_:b p a"]);
    let inner = Triple {
        subject: Term::Blank("b"),
        predicate: "p",
        object: Term::Literal(plain("y")),
    };
    let mut graph = stated.triples();
    graph.push(quoting(&inner));
    let [rdf, rdfs] = CHASED;
    for (profile, (steps, identities), labels) in [
        (Profile::Rdf, rdf, &LABELS[..4]),
        (Profile::Rdfs, rdfs, &LABELS[..]),
    ] {
        let done = complete(profile, &graph);

        let run = done.report.run.expect("a run");
        let charges = [
            Charge::Reading,
            Charge::Search,
            Charge::Evidence,
            Charge::Checking,
            Charge::Output,
        ];
        let found = [run.snapshot, done.report.closure];
        let found = found.map(|found| found.expect("ended").to_string());
        assert_eq!(charges.map(|charge| run.spend.of(charge)), steps);
        assert_eq!(run.spend.total(), steps.iter().sum::<u64>());
        assert_eq!(found, identities);
        let held = written(&done);
        let words = held.iter().flat_map(|line| line.split([' ', '<', '>']));
        let nodes: BTreeSet<&str> = words.filter(|word| created(word)).collect();
        let labels = labels.iter().chain(&NESTED_LABELS).copied();
        assert_eq!(nodes, labels.collect());
    }
}

/// INVARIANT: a report names the procedure that ran, and a chased run
/// charges its output one step for each step of the chase, one for each
/// created node and each term it was created for, and four for each triple
/// of the closure, a withheld one included.
#[test]
fn a_run_names_its_procedure_and_a_chase_charges_its_output() {
    let rounds = "bottom-up derivation to a fixpoint by stratum";
    let passes = "restricted chase of the whole theory under a termination certificate, by pass";
    let graph = Graph::new(["p rdfs:range C", "a p \"x\""]);
    for (profile, strategy) in [
        (Profile::Simple, rounds),
        (Profile::RdfsSix, rounds),
        (Profile::Rdf, passes),
        (Profile::Rdfs, passes),
    ] {
        let done = complete(profile, &graph.triples());
        let run = done.report.run.expect("a run");
        assert_eq!(run.strategy, strategy);
        let certificate = done.certificate.as_ref().expect("with evidence");
        let Grounds::Chase(chase) = &certificate.grounds else {
            assert_eq!(strategy, rounds);
            continue;
        };
        assert_eq!(strategy, passes);
        let frontiers = chase.witnesses.iter().map(|node| node.frontier.len());
        let nodes = chase.witnesses.len() + frontiers.sum::<usize>();
        assert!(nodes > chase.witnesses.len());
        let triples = done.triples.as_ref().expect("the triples").len() as u64;
        let rows = triples + withheld(&done).total();
        let output = (chase.steps.len() + nodes) as u64 + 4 * rows;
        assert_eq!(run.spend.of(Charge::Output), output);
    }
}

/// The refusal of a certificate after a change.
fn refusal(profile: Profile, change: impl FnOnce(&mut crate::Closure)) -> Mismatch {
    let graph = Graph::new(["C rdfs:subClassOf D", "D rdfs:subClassOf E", "a rdf:type C"]);
    let done = complete(profile, &graph.triples());
    let mut certificate = done.certificate.expect("a complete run has evidence");
    let Grounds::Closure(closure) = &mut certificate.grounds else {
        panic!("the profile creates no node");
    };
    change(closure);
    match Engine::new(GRANT).verify_closure(&certificate) {
        Err(Unverified::Mismatch(mismatch)) => mismatch,
        other => panic!("the certificate is corrupted: {other:?}"),
    }
}

/// COUNTEREXAMPLE: under each profile that creates no node the checker
/// refuses a closure with a row removed, with a row added and with no table
/// at all. The added row is one that the premises and the rules still admit,
/// so a check of the tables alone would accept it.
#[test]
fn a_closure_with_a_missing_or_an_extra_row_is_refused() {
    for profile in [Profile::Simple, Profile::RdfsSix] {
        let rows = refusal(profile, |closure| {
            closure.interpretation.tables[0].rows = [].into();
        });
        assert!(matches!(
            rows,
            Mismatch::Asserted { .. } | Mismatch::Law { .. }
        ));
        let last = refusal(profile, |closure| {
            let table = &mut closure.interpretation.tables[0];
            table.rows = table.rows[1..].into();
        });
        assert!(matches!(
            last,
            Mismatch::Asserted { .. } | Mismatch::Law { .. }
        ));
        let none = refusal(profile, |closure| closure.interpretation.tables = [].into());
        assert_eq!(none, Mismatch::Uncovered);
    }
    // Every term is an identifier, so a triple of one term about itself
    // starts no rule of the two profiles.
    for profile in [Profile::Simple, Profile::RdfsSix] {
        let mut added = 0;
        let extra = refusal(profile, |closure| {
            let table = &mut closure.interpretation.tables[0];
            let mut rows = table.rows.to_vec();
            let predicates: Vec<_> = rows.iter().map(|row| row[1]).collect();
            let entries = rows.iter().flatten().copied();
            let term = entries.filter(|term| !predicates.contains(term)).min();
            let term = term.expect("a term that is no predicate");
            added = u32::try_from(rows.len()).expect("a small table");
            rows.push(vec![term; 3].into());
            table.rows = rows.into();
        });
        assert_eq!(
            extra,
            Mismatch::Unfounded {
                table: 0,
                row: added
            }
        );
    }
}

/// COUNTEREXAMPLE: the checker refuses a closure with any one row removed.
/// A row that the graph states fails its claim, and a row that only a rule
/// concludes fails that rule, so a check of the claims alone would accept
/// the closure without it.
#[test]
fn a_closure_without_a_derived_row_fails_a_rule() {
    // Three triples are stated, and `C` below `E`, `a` in `D` and `a` in
    // `E` are derived.
    let (mut stated, mut derived) = (0, 0);
    for removed in 0..6 {
        let missing = refusal(Profile::RdfsSix, |closure| {
            let table = &mut closure.interpretation.tables[0];
            let mut rows = table.rows.to_vec();
            assert_eq!(rows.len(), 6);
            rows.remove(removed);
            table.rows = rows.into();
        });
        match missing {
            Mismatch::Asserted { .. } => stated += 1,
            Mismatch::Law { .. } => derived += 1,
            other => panic!("a row is missing: {other:?}"),
        }
    }
    assert_eq!((stated, derived), (3, 3));
}

/// COUNTEREXAMPLE: the checker refuses a closure that lists a row twice, in
/// one table or in two tables of the relation. Each occurrence follows, so
/// a check of what the rows state would accept them.
#[test]
fn a_closure_with_a_repeated_row_is_refused() {
    let within = refusal(Profile::RdfsSix, |closure| {
        let table = &mut closure.interpretation.tables[0];
        let mut rows = table.rows.to_vec();
        rows.push(rows[0].clone());
        table.rows = rows.into();
    });
    assert_eq!(within, Mismatch::Repeated { table: 0, row: 6 });
    let across = refusal(Profile::RdfsSix, |closure| {
        let mut tables = closure.interpretation.tables.to_vec();
        let mut second = tables[0].clone();
        second.rows = second.rows[..1].into();
        tables.push(second);
        closure.interpretation.tables = tables.into();
    });
    assert_eq!(across, Mismatch::Repeated { table: 1, row: 0 });
}

/// COUNTEREXAMPLE: the checker refuses a derivation whose rule step takes
/// another premise, and one that lacks its last step.
#[test]
fn a_corrupted_derivation_is_refused() {
    let swapped = refusal(Profile::RdfsSix, |closure| {
        let steps = closure.derivation.steps.iter_mut();
        for step in steps {
            if let Step::Rule { premises, .. } = step {
                premises.reverse();
            }
        }
    });
    assert!(matches!(swapped, Mismatch::Premise { .. }));
    let short = refusal(Profile::RdfsSix, |closure| {
        let steps = closure.derivation.steps.to_vec();
        closure.derivation.steps = steps[..steps.len() - 1].into();
    });
    assert!(matches!(short, Mismatch::Unfounded { .. }));
}

/// BOUNDARY: a run one step short of the end of each kind of work stops in
/// that work. It returns no triple and no count, is not complete, spends no
/// more than its ceiling and names what remains. The whole work completes.
#[test]
fn a_ceiling_ends_a_run_with_a_labelled_stop() {
    for profile in [Profile::RdfsSix, Profile::Rdf] {
        stopped(profile);
    }
}

/// Stops a run of a profile in each kind of work, and on cancellation.
fn stopped(profile: Profile) {
    let graph = Graph::new(["C rdfs:subClassOf D", "a rdf:type C"]);
    let graph = graph.triples();
    let whole = complete(profile, &graph).report.run.expect("a run").spend;
    let charges = [
        Charge::Reading,
        Charge::Search,
        Charge::Evidence,
        Charge::Checking,
        Charge::Output,
    ];
    let mut through = 0;
    for charge in charges {
        assert!(whole.of(charge) > 0);
        through += whole.of(charge);
        let done = capped(profile, &graph, through - 1);
        let report = done.report;
        assert!(done.triples.is_none() && done.certificate.is_none());
        assert!(report.tally.is_none() && report.closure.is_none());
        assert_eq!(report.completeness, Completeness::Incomplete);
        let unfinished = report.unfinished.expect("the run stopped");
        assert_eq!(unfinished.charge, charge);
        assert_eq!(report.evaluation, Evaluation::Stopped(unfinished.stop));
        assert!(matches!(unfinished.stop, Stop::BudgetExhausted(_)));
        let spend = report.run.expect("a run").spend;
        assert!(spend.total() < through && spend.total() >= through - whole.of(charge));
    }
    assert_eq!(through, whole.total());
    assert!(capped(profile, &graph, through).triples.is_some());

    let cancellation = Cancellation::new();
    cancellation.cancel();
    let regime = Regime {
        profile,
        resource: WIDE,
    };
    let done = Engine::new(GRANT).materialize(&graph, &regime, &cancellation);
    assert_eq!(done.report.evaluation, Evaluation::Stopped(Stop::Cancelled));
    assert!(done.triples.is_none());
}

/// BOUNDARY: a subject that RDF does not admit, at any depth, and ceilings
/// that the host does not grant or the theory passes, are refused with the
/// path of the fault and no output.
#[test]
fn an_input_that_is_not_admitted_is_refused_with_its_path() {
    let refused = |done: Materialized<'_, '_>| -> Vec<(Kind, String, Cause)> {
        assert!(done.triples.is_none() && done.report.run.is_none());
        assert_eq!(done.report.evaluation, Evaluation::Inapplicable);
        let Input::Invalid(rejection) = done.report.input else {
            panic!("the input is refused");
        };
        let faults = rejection.diagnostics().iter();
        let read = faults.map(|each| (each.kind(), each.path().to_string(), each.cause().clone()));
        read.collect()
    };
    let bad = Triple {
        subject: Term::Literal(plain("x")),
        predicate: "p",
        object: Term::Iri("b"),
    };
    let nested = Triple {
        subject: Term::Iri("a"),
        predicate: "p",
        object: Term::Triple(&bad),
    };
    let graph = [bad, nested];
    let subject = |path: &str| {
        let cause = Cause::Graph(GraphFault::Subject);
        (Kind::InvalidInput, path.into(), cause)
    };
    assert_eq!(
        refused(capped(Profile::Simple, &graph, WIDE.steps)),
        [
            subject("triples[0].subject"),
            subject("triples[1].object.subject")
        ]
    );
    assert_eq!(
        refused(capped(Profile::Simple, &[], WIDE.steps + 1)),
        [(
            Kind::Refused,
            "envelopes.resource.steps".into(),
            Cause::Contract(ContractError::BroaderThanGrant)
        )]
    );
    let regime = Regime {
        profile: Profile::Rdfs,
        resource: ResourceEnvelope {
            source_units: 8,
            ..WIDE
        },
    };
    let done = Engine::new(GRANT).materialize(&[], &regime, &Cancellation::new());
    let faults = refused(done);
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].0, Kind::LimitExceeded);
}

/// The labels of the created nodes that a complete run gives a class.
fn members(done: &Materialized<'_, '_>, class: &str) -> Vec<String> {
    let class = format!(" rdf:type {class}");
    let held = written(done).into_iter();
    let label = |line: String| {
        let label = line.strip_suffix(&class)?.strip_prefix("_:")?;
        created(&line).then(|| label.to_string())
    };
    held.filter_map(label).collect()
}

/// BOUNDARY: a rule with no premise creates its node once, over the empty
/// graph and over one that has a member of each class. A chase that took the
/// member of the graph for the node would leave the node out. The profiles
/// that do not run the rules create none.
#[test]
fn a_rule_with_no_premise_creates_its_node_once() {
    let datatypes = ["rdf:langString", "rdf:dirLangString", XSD_STRING];
    let typed = datatypes.map(|class| format!("_:b rdf:type {class}"));
    let mut typed: Vec<&str> = typed.iter().map(String::as_str).collect();
    typed.push("_:b rdf:type rdfs:Proposition");
    for lines in [vec![], typed] {
        let graph = Graph::new(lines);
        let of = |profile| complete(profile, &graph.triples());
        let done = of(Profile::Rdf);
        assert_eq!(creating(&done), [(Rule::RdfD1a, 3)]);
        for class in datatypes {
            assert_eq!(members(&done, class).len(), 1, "{class}");
        }
        let done = of(Profile::Rdfs);
        assert_eq!(creating(&done), [(Rule::RdfD1a, 3), (Rule::Rdfs14a, 1)]);
        assert_eq!(members(&done, "rdfs:Proposition").len(), 1);
        for profile in [Profile::Simple, Profile::RdfsSix] {
            assert_eq!(creating(&of(profile)), []);
        }
    }
}

/// COUNTEREXAMPLE: a label of an output that is fed back names a node of the
/// graph, so the node that would have that label takes another one. The
/// label can stand as a subject, as an object or in a triple term alone. A
/// label that did not depend on the graph would make the two nodes one, and
/// the node of the graph would have the type. A label of the graph that only
/// starts like a derived one changes none.
#[test]
fn a_label_that_the_graph_holds_is_not_given_to_a_new_node() {
    let label = |done: &Materialized<'_, '_>| -> String {
        let [label] = &members(done, XSD_STRING)[..] else {
            panic!("one node is created for the datatype");
        };
        label.clone()
    };
    let first = label(&complete(Profile::Rdf, &[]));
    let numbered = format!("{first}-1");
    let about = |label| Triple {
        subject: Term::Blank(label),
        predicate: "p",
        object: Term::Iri("a"),
    };
    let within = Triple {
        object: Term::Blank(&first),
        ..about("b")
    };
    let nested = Triple {
        object: Term::Triple(&within),
        ..about("b")
    };
    let object = Triple {
        subject: Term::Iri("a"),
        ..within
    };
    let (plainly, again) = (about(&first), about(&numbered));
    let cases: [(&[Triple<'_>], &str); 7] = [
        (&[about("b")], &first),
        (&[about("ek0")], &first),
        (&[about(&first)], &numbered),
        (&[object], &numbered),
        (&[quoting(&plainly)], &numbered),
        (&[quoting(&nested)], &numbered),
        (&[about(&first), quoting(&again)], &format!("{first}-2")),
    ];
    for (graph, expected) in cases {
        let done = complete(Profile::Rdf, graph);
        assert_eq!(label(&done), expected);
    }
}

/// The certificate of a run whose profile creates nodes, after a change of
/// its chase, as the checker answers it.
fn forged(
    profile: Profile,
    graph: &[Triple<'_>],
    change: impl FnOnce(&crate::PreparedTheory, &mut Chase),
) -> Mismatch {
    let done = complete(profile, graph);
    let mut certificate = done.certificate.expect("a complete run has evidence");
    let Grounds::Chase(chase) = &mut certificate.grounds else {
        panic!("the profile creates a node");
    };
    change(&certificate.theory, chase);
    match Engine::new(GRANT).verify_closure(&certificate) {
        Err(Unverified::Mismatch(mismatch)) => mismatch,
        other => panic!("the certificate is corrupted: {other:?}"),
    }
}

/// Leaves out some steps of a chase, every step that rests on one of them
/// and the rows that a predicate names, and numbers the rest again.
fn drop_steps(
    chase: &mut Chase,
    first: &dyn Fn(&ChaseStep) -> bool,
    row: &dyn Fn(&[Value]) -> bool,
) {
    let mut places: Vec<Option<u32>> = Vec::new();
    let mut kept: Vec<ChaseStep> = Vec::new();
    for step in &chase.steps {
        let mut step = step.clone();
        let gone = first(&step);
        let move_to = |place: &mut u32| {
            let held = places[*place as usize];
            *place = held.unwrap_or_default();
            held.is_some()
        };
        let rests = match &mut step {
            ChaseStep::Claim(_) => true,
            ChaseStep::Rule { premises, .. } | ChaseStep::Trigger { premises, .. } => {
                premises.iter_mut().all(move_to)
            }
            ChaseStep::Head { trigger, .. } => [trigger].into_iter().all(move_to),
        };
        let place = u32::try_from(kept.len()).expect("a small chase");
        places.push((rests && !gone).then_some(place));
        if rests && !gone {
            kept.push(step);
        }
    }
    chase.steps = kept.into();
    for table in &mut chase.tables {
        let rows = table.rows.iter().filter(|held| !row(&held.values));
        table.rows = rows.cloned().collect();
    }
}

/// Leaves the last witness of a chase out with its firing and its rows.
fn drop_witness(chase: &mut Chase) {
    let last = u32::try_from(chase.witnesses.len() - 1).expect("a small chase");
    let fires = |step: &ChaseStep| match step {
        ChaseStep::Trigger { witnesses, .. } => **witnesses == [last],
        _ => false,
    };
    drop_steps(chase, &fires, &|row| row.contains(&Value::Witness(last)));
    chase.witnesses = chase.witnesses[..chase.witnesses.len() - 1].into();
}

/// COUNTEREXAMPLE: the checker refuses a chase that leaves out the firing of
/// a rule with no premise, or the type of its node. What is left is
/// consistent and each step follows, so a check of the steps alone would
/// accept both. A chase that names a question is evidence about it and not
/// of a materialization.
#[test]
fn a_chase_without_a_firing_or_a_triple_of_its_node_is_refused() {
    for profile in [Profile::Rdf, Profile::Rdfs] {
        let removed = forged(profile, &[], |_, chase| drop_witness(chase));
        assert!(matches!(
            removed,
            Mismatch::Chase(ChaseFault::Active { .. })
        ));
    }
    let untyped = forged(Profile::Rdf, &[], |_, chase| {
        let typed = |step: &ChaseStep| {
            matches!(
                step,
                ChaseStep::Head {
                    trigger: _,
                    atom: 1
                }
            )
        };
        let node = |row: &[Value]| matches!(row, [Value::Witness(_), _, _]);
        drop_steps(chase, &typed, &node);
    });
    assert!(matches!(
        untyped,
        Mismatch::Chase(ChaseFault::Active { .. } | ChaseFault::Unlisted { .. })
    ));
    let asked = forged(Profile::Rdf, &[], |theory, chase| {
        chase.question = Some(theory.snapshot());
    });
    let named = matches!(
        asked,
        Mismatch::Chase(ChaseFault::Question {
            expected: None,
            found: Some(_)
        })
    );
    assert!(named);
}

/// COUNTEREXAMPLE: the checker refuses a chase whose certificate is that of
/// another graph under the same rules, or names a selection without the
/// axioms or the graph. The rules and the rows are right in each, so a check
/// of the chase without its certificate would accept them.
#[test]
fn a_chase_under_the_certificate_of_another_source_is_refused() {
    let graph = Graph::new(["a p b"]);
    for profile in [Profile::Rdf, Profile::Rdfs] {
        let other = complete(profile, &[]).certificate.expect("with evidence");
        let Grounds::Chase(other) = other.grounds else {
            panic!("{profile:?} creates a node");
        };
        let snapshot = forged(profile, &graph.triples(), |_, chase| {
            assert_eq!(chase.certificate.program, other.certificate.program);
            chase.certificate = other.certificate.clone();
        });
        let selection = |left_out: usize| {
            forged(profile, &graph.triples(), |theory, chase| {
                let mut scopes = Program::premises(theory);
                assert_eq!(scopes.len(), 2);
                scopes.remove(left_out);
                let source = source_identity(theory, scopes);
                chase.certificate.source = source.expect("scopes of the theory");
            })
        };
        for refused in [snapshot, selection(0), selection(1)] {
            assert!(matches!(
                refused,
                Mismatch::Termination(Uncertain::Source { .. })
            ));
        }
    }
}

/// INVARIANT: weak acyclicity certifies the rules of both regimes that
/// create nodes, so no graph is refused for them.
#[test]
fn the_regimes_that_create_nodes_are_certified() {
    for profile in [Profile::Rdf, Profile::Rdfs] {
        let certificate = complete(profile, &[]).certificate.expect("with evidence");
        let Grounds::Chase(chase) = certificate.grounds else {
            panic!("{profile:?} creates a node");
        };
        assert_eq!(chase.certificate.criterion(), Criterion::WeakAcyclicity);
    }
}

/// The lines about a created node with each label replaced by a number, in
/// the order in which `labels` lists it.
fn numbered(done: &Materialized<'_, '_>, labels: &[String]) -> BTreeSet<String> {
    let numbered = |line: String| {
        let labels = labels.iter().enumerate();
        labels.fold(line, |line, (at, label)| {
            line.replace(label.as_str(), &at.to_string())
        })
    };
    written(done).into_iter().map(numbered).collect()
}

/// The label of the created node that stands as an object of a subject and
/// a predicate.
fn node_at(done: &Materialized<'_, '_>, start: &str) -> Vec<String> {
    let label = |line: String| Some(line.strip_prefix(start)?.strip_prefix("_:")?.to_string());
    let held = written(done).into_iter().filter(|line| created(line));
    held.filter_map(label).collect()
}

fn tagged<'a>(datatype: &'a str, language: &'a str) -> Literal<'a> {
    Literal {
        datatype,
        language: Some(language),
        ..plain("x")
    }
}

/// INVARIANT: `rdfD1` creates one node for a literal of a recognized
/// datatype, which has the type and stands in each triple that has the
/// literal as its object. `"x"@en` and `"x"@EN` share one node. The plain
/// string `"x"` has its own node across all three occurrences.
#[test]
fn a_literal_has_one_node_whatever_the_number_of_its_triples() {
    let language = full("rdf:langString");
    let stated = Graph::new(["a p \"x\"", "a q \"x\"", "b p \"x\""]);
    let mut graph = stated.triples();
    for (subject, tag) in [("c", "en"), ("d", "EN")] {
        graph.push(Triple {
            subject: Term::Iri(subject),
            predicate: "p",
            object: Term::Literal(tagged(&language, tag)),
        });
    }
    let done = complete(Profile::Rdf, &graph);
    assert_eq!(creating(&done), [(Rule::RdfD1, 2), (Rule::RdfD1a, 3)]);
    let [node] = &node_at(&done, "a p ")[..] else {
        panic!("the literal has one node");
    };
    let [other] = &node_at(&done, "c p ")[..] else {
        panic!("the other literal has one node");
    };
    let held = numbered(&done, &[node.clone(), other.clone()]);
    let expected = [
        "a p _:0",
        "a q _:0",
        "b p _:0",
        "c p _:1",
        "d p _:1",
        &format!("_:0 rdf:type {XSD_STRING}"),
        "_:1 rdf:type rdf:langString",
    ];
    let about = |line: &&String| line.contains("_:0") || line.contains("_:1");
    assert_eq!(
        held.iter().filter(about).cloned().collect::<BTreeSet<_>>(),
        lines(expected)
    );
    for profile in [Profile::Simple, Profile::RdfsSix] {
        assert_eq!(creating(&complete(profile, &graph)), []);
    }
}

/// COUNTEREXAMPLE: `rdfD1` has a premise that is a literal, that it is the
/// object of a triple of the graph and that its datatype is recognized. A build
/// that puts a node inside a triple term also gives one to a literal there. Each
/// recognized datatype gives the node its own type. A rule that typed the
/// literal of an unknown datatype would conclude what the regime does not
/// entail.
#[test]
fn no_node_is_created_without_a_literal_of_a_recognized_datatype() {
    let object = |object| Triple {
        subject: Term::Iri("a"),
        predicate: "p",
        object,
    };
    let unknown = Literal {
        datatype: "http://www.w3.org/2001/XMLSchema#integer",
        ..plain("1")
    };
    let inner = object(Term::Literal(plain("x")));
    let run = |term| complete(Profile::Rdf, &[object(term)]);
    let of = |term| creating(&run(term));
    let both = [(Rule::RdfD1, 1), (Rule::RdfD1a, 3)];
    let (language, directed) = (full("rdf:langString"), full("rdf:dirLangString"));
    let directional = Literal {
        direction: Some(Direction::LeftToRight),
        ..tagged(&directed, "en")
    };
    for (literal, class) in [
        (plain("x"), XSD_STRING),
        (tagged(&language, "en"), "rdf:langString"),
        (directional, "rdf:dirLangString"),
    ] {
        let done = run(Term::Literal(literal));
        assert_eq!(creating(&done), both, "{class}");
        // The other member is the node of the rule with no premise.
        assert_eq!(members(&done, class).len(), 2, "{class}");
    }
    for term in [
        Term::Iri("x"),
        Term::Blank("x"),
        Term::Literal(unknown),
        Term::Triple(&inner),
    ] {
        let nested = cfg!(feature = "construction-exercise") && matches!(term, Term::Triple(_));
        assert_eq!(of(term), both[usize::from(!nested)..]);
    }
}

/// INVARIANT: the rules of RDFS reach the node of a literal, and the
/// conclusion about the literal itself stays withheld. A literal that is a
/// class above its own datatype makes its node a member of itself, and the
/// run ends. A form that created a node for each triple would not.
#[test]
fn the_rules_of_a_schema_reach_the_node_of_a_literal() {
    let graph = Graph::new(["p rdfs:range C", "C rdfs:subClassOf D", "a p \"x\""]);
    let done = complete(Profile::Rdfs, &graph.triples());
    let [node] = &node_at(&done, "a p ")[..] else {
        panic!("the literal has one node");
    };
    let held = numbered(&done, core::slice::from_ref(node));
    let typed = format!("_:0 rdf:type {XSD_STRING}");
    for line in [
        "_:0 rdf:type C",
        "_:0 rdf:type D",
        "_:0 rdf:type rdfs:Literal",
        "_:0 rdf:type rdfs:Resource",
        &typed,
    ] {
        assert!(held.contains(line), "{line}");
    }
    // The literal itself is a member of C, D and rdfs:Resource.
    assert_eq!(withheld(&done).literal_subject, 3);

    let above = format!("{XSD_STRING} rdfs:subClassOf \"x\"");
    let graph = Graph::new([above.as_str()]);
    let done = complete(Profile::Rdfs, &graph.triples());
    let [node] = &node_at(&done, &format!("{XSD_STRING} rdfs:subClassOf "))[..] else {
        panic!("the literal has one node");
    };
    let held = numbered(&done, core::slice::from_ref(node));
    assert!(held.contains("_:0 rdf:type \"x\""));
    assert!(held.contains("_:0 rdf:type _:0"));
}

/// COUNTEREXAMPLE: the checker refuses a node that two literals share, a
/// triple of a node that no step concludes and a chase without the node of
/// one literal. The rows of the first are closed under every rule, so a
/// check of the rows alone would accept them.
#[test]
fn a_shared_an_unsupported_and_a_missing_node_are_refused() {
    let graph = Graph::new(["a p \"x\"", "a p \"y\""]);
    let graph = graph.triples();
    let of = |chase: &Chase| -> Vec<u32> {
        let nodes = (0_u32..).zip(&chase.witnesses);
        let nodes = nodes.filter(|(_, witness)| !witness.frontier.is_empty());
        nodes.map(|(at, _)| at).collect()
    };
    let shared = forged(Profile::Rdf, &graph, |_, chase| {
        let [kept, gone] = of(chase)[..] else {
            panic!("each literal has a node");
        };
        let share = |value: &mut Value| {
            if *value == Value::Witness(gone) {
                *value = Value::Witness(kept);
            }
        };
        for table in &mut chase.tables {
            let mut seen = BTreeSet::new();
            let mut rows = table.rows.to_vec();
            rows.iter_mut()
                .flat_map(|row| &mut row.values)
                .for_each(share);
            rows.retain(|row| seen.insert(row.values.clone()));
            table.rows = rows.into();
        }
        for step in &mut chase.steps {
            match step {
                ChaseStep::Rule { substitution, .. } => substitution.iter_mut().for_each(share),
                ChaseStep::Trigger { witnesses, .. } if **witnesses == [gone] => {
                    *witnesses = [kept].into();
                }
                _ => {}
            }
        }
    });
    assert!(matches!(
        shared,
        Mismatch::Chase(ChaseFault::Created { .. })
    ));

    let unsupported = forged(Profile::Rdf, &graph, |_, chase| {
        let node = Value::Witness(of(chase)[0]);
        let mut tables = chase.tables.iter_mut();
        let triples = tables.find(|table| table.rows[0].values.len() == 3);
        let triples = triples.expect("the triples");
        let mut rows = triples.rows.to_vec();
        let mut row = rows[0].clone();
        row.values = [node; 3].into();
        rows.push(row);
        triples.rows = rows.into();
    });
    assert!(matches!(unsupported, Mismatch::Unfounded { .. }));

    // The witnesses are in the order of their identities, so the firing of a
    // literal is taken by its frontier.
    let missing = forged(Profile::Rdf, &graph, |_, chase| {
        let node = of(chase)[0];
        let last = u32::try_from(chase.witnesses.len() - 1).expect("a small chase");
        swap(chase, node, last);
        drop_witness(chase);
    });
    assert!(matches!(
        missing,
        Mismatch::Chase(ChaseFault::Active { .. })
    ));
}

/// Exchanges two witnesses of a chase wherever they are named.
fn swap(chase: &mut Chase, one: u32, other: u32) {
    let turn = |witness: u32| match witness {
        _ if witness == one => other,
        _ if witness == other => one,
        _ => witness,
    };
    let turned = |value: &mut Value| {
        if let Value::Witness(witness) = value {
            *witness = turn(*witness);
        }
    };
    chase.witnesses.swap(one as usize, other as usize);
    let rows = chase.tables.iter_mut().flat_map(|table| &mut table.rows);
    rows.flat_map(|row| &mut row.values).for_each(turned);
    for step in &mut chase.steps {
        match step {
            ChaseStep::Rule { substitution, .. } => substitution.iter_mut().for_each(turned),
            ChaseStep::Trigger { witnesses, .. } => {
                witnesses
                    .iter_mut()
                    .for_each(|witness| *witness = turn(*witness));
            }
            ChaseStep::Claim(_) | ChaseStep::Head { .. } => {}
        }
    }
}

/// INVARIANT: `rdfs14` creates one node for a triple term, which is a
/// proposition and stands in each triple that has the triple term as its
/// object. A triple term inside another has one only in a build that puts it
/// in its place, and neither has a node of any other kind. An implementation for
/// each occurrence would create two nodes for the outer one.
#[test]
fn a_triple_term_has_one_node_that_is_a_proposition() {
    let about = |subject, object| Triple {
        subject: Term::Iri(subject),
        predicate: "p",
        object,
    };
    let inner = about("s", Term::Iri("o"));
    let outer = about("t", Term::Triple(&inner));
    let graph = [
        about("a", Term::Triple(&outer)),
        about("b", Term::Triple(&outer)),
    ];
    let done = complete(Profile::Rdfs, &graph);
    let premise_free = [(Rule::RdfD1a, 3), (Rule::Rdfs14a, 1)];
    let mut both = premise_free.to_vec();
    let nested = u64::from(cfg!(feature = "construction-exercise"));
    both.insert(1, (Rule::Rdfs14, 1 + nested));
    assert_eq!(creating(&done), both);
    let nodes = node_at(&done, "a p ");
    assert_eq!(nodes.len(), 1);
    assert_eq!(node_at(&done, "b p "), nodes);
    let held = numbered(&done, &nodes);
    assert!(held.contains("_:0 rdf:type rdfs:Proposition"));
    assert!(held.contains("_:0 rdf:type rdfs:Resource"));

    let plainly = [about("a", Term::Iri("o"))];
    assert_eq!(creating(&complete(Profile::Rdfs, &plainly)), premise_free);
    let others = [(Rule::RdfD1a, 3)];
    assert_eq!(creating(&complete(Profile::Rdf, &graph)), others);
    for profile in [Profile::Simple, Profile::RdfsSix] {
        assert_eq!(creating(&complete(profile, &graph)), []);
    }
}
