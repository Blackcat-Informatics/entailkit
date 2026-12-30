// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A closure of small graphs from the text of sections 8.1.1 and 9.2.1 of RDF
//! 1.2 Semantics, with no code of the engine.
//!
//! The patterns are applied to triples with any term in any place until
//! nothing is new. A literal and a triple term of the graph have one node
//! each, as the fragment of the two regimes states.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;

use super::super::*;

/// A term by its content. The text of a literal ends with its tag in lower
/// case.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Word {
    Iri(String),
    Blank(String),
    Literal(String, String),
    Quoted(Box<Fact>),
}

type Fact = [Word; 3];

/// The axiomatic triples of the two regimes, without those of an `rdf:_n`.
const RDF_AXIOMS: &str = "type type Property|subject type Property|predicate type Property|\
    object type Property|reifies type Property|first type Property|rest type Property|\
    value type Property|nil type List";
const DOMAINS: &str = "type Resource|reifies Resource|domain Property|range Property|\
    subPropertyOf Property|subClassOf Class|subject Statement|predicate Statement|\
    object Statement|member Resource|first List|rest List|seeAlso Resource|\
    isDefinedBy Resource|comment Resource|label Resource|value Resource";
const RANGES: &str = "type Class|reifies Proposition|domain Class|range Class|\
    subPropertyOf Property|subClassOf Class|subject Resource|predicate Resource|\
    object Resource|member Resource|first Resource|rest List|seeAlso Resource|\
    isDefinedBy Resource|comment Literal|label Literal|value Resource";
const RDFS_AXIOMS: &str = "Alt subClassOf Container|Bag subClassOf Container|\
    Seq subClassOf Container|ContainerMembershipProperty subClassOf Property|\
    Proposition subClassOf Resource|isDefinedBy subPropertyOf seeAlso|\
    Datatype subClassOf Class";

/// The term that a local name of one of the two vocabularies names.
fn name(local: &str) -> Word {
    let rdf = [
        "type",
        "Property",
        "Statement",
        "List",
        "subject",
        "predicate",
        "object",
        "reifies",
        "first",
        "rest",
        "value",
        "nil",
        "Alt",
        "Bag",
        "Seq",
        "langString",
        "dirLangString",
    ];
    let space = if rdf.contains(&local) { RDF } else { RDFS };
    Word::Iri(format!("{space}{local}"))
}

fn stated(line: &str) -> Fact {
    let words: Vec<Word> = line.split_whitespace().map(name).collect();
    words.try_into().expect("an axiom has three names")
}

/// The content of a term.
fn word(term: Term<'_>) -> Word {
    match term {
        Term::Iri(iri) => Word::Iri(iri.into()),
        Term::Blank(label) => Word::Blank(label.into()),
        Term::Literal(literal) => {
            let tag = literal.language.unwrap_or_default().to_lowercase();
            let text = format!("{}@{tag}", literal.lexical);
            Word::Literal(text, literal.datatype.into())
        }
        Term::Triple(inner) => Word::Quoted(Box::new(fact(inner))),
        Term::Built(built) => Word::Quoted(Box::new(fact(&built.triple()))),
    }
}

fn fact(triple: &Triple<'_>) -> Fact {
    [
        word(triple.subject),
        Word::Iri(triple.predicate.into()),
        word(triple.object),
    ]
}

/// Each triple that appears in one: itself and the content of each triple term
/// in it.
fn appearing(fact: &Fact) -> Vec<&Fact> {
    let mut all = vec![fact];
    let mut at = 0;
    while let Some(&held) = all.get(at) {
        for term in held {
            if let Word::Quoted(inner) = term {
                all.push(inner);
            }
        }
        at += 1;
    }
    all
}

/// `ttt[term/node]`.
fn replaced(fact: &Fact, term: &Word, node: &Word) -> Fact {
    fact.each_ref().map(|held| match held {
        _ if held == term => node.clone(),
        Word::Quoted(inner) => Word::Quoted(Box::new(replaced(inner, term, node))),
        _ => held.clone(),
    })
}

/// A new node, by what it is created for.
fn node(purpose: &Word) -> Word {
    Word::Blank(format!("ek{purpose:?}"))
}

/// What follows from one triple and the triples that hold.
fn follows(
    rdfs: bool,
    held: &BTreeSet<Fact>,
    one: &Fact,
    nodes: &BTreeMap<Word, Word>,
) -> Vec<Fact> {
    let is = |term: &Word, class: &str| [term.clone(), name("type"), name(class)];
    let mut new = Vec::new();
    // `rdfD1` and `rdfs14`.
    new.extend(nodes.iter().map(|(term, node)| replaced(one, term, node)));
    for inner in appearing(one) {
        // `rdfD2`.
        new.push(is(&inner[1], "Property"));
        if rdfs {
            // `rdfs4`.
            new.extend(inner.iter().map(|term| is(term, "Resource")));
        }
    }
    if !rdfs {
        return new;
    }
    let [x, relation, y] = one;
    if *relation == name("type") {
        let below = |over: &str, class: &str| [x.clone(), name(over), name(class)];
        // `rdfs6`, `rdfs8`, `rdfs10`, `rdfs12` and `rdfs13`.
        if *y == name("Property") {
            new.push([x.clone(), name("subPropertyOf"), x.clone()]);
        }
        if *y == name("Class") {
            new.push(below("subClassOf", "Resource"));
            new.push([x.clone(), name("subClassOf"), x.clone()]);
        }
        if *y == name("ContainerMembershipProperty") {
            new.push(below("subPropertyOf", "member"));
        }
        if *y == name("Datatype") {
            new.push(below("subClassOf", "Literal"));
        }
    }
    let schema = ["domain", "range", "subPropertyOf", "subClassOf"].map(name);
    let Some(kind) = schema.iter().position(|name| name == relation) else {
        return new;
    };
    for [s, p, o] in held {
        match kind {
            // `rdfs2` and `rdfs3`.
            0 if p == x => new.push([s.clone(), name("type"), y.clone()]),
            1 if p == x => new.push([o.clone(), name("type"), y.clone()]),
            // `rdfs7`.
            2 if p == x => new.push([s.clone(), y.clone(), o.clone()]),
            // `rdfs9`.
            3 if *p == name("type") && o == x => new.push([s.clone(), p.clone(), y.clone()]),
            _ => {}
        }
        // `rdfs5` and `rdfs11`.
        if kind >= 2 && p == relation && s == y {
            new.push([x.clone(), p.clone(), o.clone()]);
        }
    }
    new
}

/// The closure of a graph, with the triples that RDF can state.
fn reference(rdfs: bool, graph: &[Triple<'_>]) -> BTreeSet<Fact> {
    let datatypes = [
        name("langString"),
        name("dirLangString"),
        Word::Iri(XSD_STRING.into()),
    ];
    let mut held: BTreeSet<Fact> = graph.iter().map(fact).collect();
    let mut nodes = BTreeMap::new();
    let mut new: Vec<Fact> = RDF_AXIOMS.split('|').map(stated).collect();
    for one in &held {
        for term in appearing(one).into_iter().flatten() {
            let class = match term {
                Word::Literal(_, datatype) => Word::Iri(datatype.clone()),
                Word::Quoted(_) if rdfs => name("Proposition"),
                _ => continue,
            };
            if datatypes.contains(&class) || matches!(term, Word::Quoted(_)) {
                nodes.insert(term.clone(), node(term));
                new.push([node(term), name("type"), class]);
            }
        }
    }
    // `rdfD1a`.
    for datatype in &datatypes {
        new.push([node(datatype), name("type"), datatype.clone()]);
    }
    if rdfs {
        for (table, relation) in [(DOMAINS, "domain"), (RANGES, "range")] {
            let line = |line: &str| line.trim().replacen(' ', &format!(" {relation} "), 1);
            new.extend(table.split('|').map(|entry| stated(&line(entry))));
        }
        new.extend(RDFS_AXIOMS.split('|').map(stated));
        // `rdfs1` and `rdfs14a`.
        for datatype in datatypes {
            new.push([datatype, name("type"), name("Datatype")]);
        }
        let some = name("Proposition");
        new.push([node(&some), name("type"), some]);
    }
    while !new.is_empty() {
        held.extend(new);
        let all = held.iter();
        let all = all.flat_map(|one| follows(rdfs, &held, one, &nodes));
        let all: BTreeSet<Fact> = all.collect();
        new = all.difference(&held).cloned().collect();
    }
    let states = |[subject, predicate, _]: &Fact| {
        matches!(subject, Word::Iri(_) | Word::Blank(_)) && matches!(predicate, Word::Iri(_))
    };
    held.retain(states);
    held
}

/// The new labels of a term, each renamed by a function.
fn rename(term: &Word, to: &dyn Fn(&str) -> String) -> Word {
    match term {
        Word::Blank(label) if label.starts_with("ek") => Word::Blank(to(label)),
        Word::Quoted(inner) => {
            Word::Quoted(Box::new(inner.each_ref().map(|term| rename(term, to))))
        }
        _ => term.clone(),
    }
}

/// The triples with a number in place of each new label.
///
/// Each label has a class, and a round parts the labels of one class by the
/// triples that hold them, with the classes of the others. When no round parts
/// more, one label of the first class with two is set apart. Every label then
/// has a class of its own, so two graphs with one result are equal up to a
/// renaming.
fn canonical(facts: &BTreeSet<Fact>) -> BTreeSet<Fact> {
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    for one in facts {
        for term in appearing(one).into_iter().flatten() {
            if let Word::Blank(label) = term
                && label.starts_with("ek")
            {
                classes.insert(label.clone(), 0);
            }
        }
    }
    let labelled: Vec<&Fact> = facts
        .iter()
        .filter(|one| {
            let mut terms = appearing(one).into_iter().flatten();
            terms.any(|term| matches!(term, Word::Blank(label) if label.starts_with("ek")))
        })
        .collect();
    loop {
        let shape = |own: &str| {
            let to = |label: &str| {
                let class = classes[label];
                format!("{class}{}", if label == own { "*" } else { "" })
            };
            let renamed = labelled
                .iter()
                .map(|one| one.each_ref().map(|term| rename(term, &to)));
            let mut about: Vec<Fact> = renamed
                .filter(|one| format!("{one:?}").contains('*'))
                .collect();
            about.sort();
            (classes[own], about)
        };
        let shapes: BTreeMap<String, _> = classes
            .keys()
            .map(|own| (own.clone(), shape(own)))
            .collect();
        let distinct: BTreeSet<_> = shapes.values().collect();
        let ranked = |shape| {
            distinct
                .iter()
                .position(|held| *held == shape)
                .expect("listed")
        };
        let before = classes.values().collect::<BTreeSet<_>>().len();
        let parted: BTreeMap<String, usize> = shapes
            .iter()
            .map(|(own, shape)| (own.clone(), 2 * ranked(shape) + 1))
            .collect();
        let count = distinct.len();
        classes = parted;
        if count == classes.len() {
            break;
        }
        if count == before {
            let mut seen = BTreeSet::new();
            let twice = classes
                .values()
                .copied()
                .filter(|&class| !seen.insert(class))
                .min();
            let own = classes.values_mut().find(|class| Some(**class) == twice);
            *own.expect("two labels share a class") -= 1;
        }
    }
    let to = |label: &str| classes[label].to_string();
    facts
        .iter()
        .map(|one| one.each_ref().map(|term| rename(term, &to)))
        .collect()
}

/// A sequence of numbers that a seed fixes.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % count as u64).expect("a small number")
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// INVARIANT: the closure of a random graph with triple terms that nest three
/// deep is the closure that the text of the specification gives, up to the
/// labels of the new nodes. The schema predicates stand in the graph and inside
/// the triple terms, so a rule that read a triple term as a triple would give
/// more.
#[test]
fn random_graphs_with_nested_triple_terms_have_the_closure_of_the_text() {
    let language = full("rdf:langString");
    let schema = [
        "rdf:type",
        "rdfs:domain",
        "rdfs:range",
        "rdfs:subPropertyOf",
        "rdfs:subClassOf",
    ]
    .map(full);
    let subjects = [Term::Iri("a"), Term::Iri("q"), Term::Blank("m")];
    let predicates = [
        "p", "q", "p", "q", &schema[0], &schema[1], &schema[2], &schema[3], &schema[4],
    ];
    // One leaf stands nowhere but as an object, so only its place types it.
    let leaves = [
        Term::Iri("o"),
        Term::Iri("a"),
        Term::Iri("q"),
        Term::Blank("m"),
        Term::Literal(plain("x")),
        Term::Literal(tagged(&language, "en")),
        Term::Literal(tagged(&language, "EN")),
        Term::Literal(Literal {
            datatype: "other",
            ..plain("x")
        }),
    ];
    let mut rebuilt = 0;
    for seed in 0..24 {
        let mut numbers = Numbers(seed);
        let mut triple = |object| Triple {
            subject: numbers.of(&subjects),
            predicate: numbers.of(&predicates),
            object,
        };
        let mut pick = Numbers(seed + 1000);
        let low = [(); 2].map(|()| triple(pick.of(&leaves)));
        let middle = low.each_ref().map(|inner| triple(Term::Triple(inner)));
        let high = middle.each_ref().map(|inner| triple(Term::Triple(inner)));
        let nested = [&low, &middle, &high].map(|level| level.each_ref().map(Term::Triple));
        let mut graph = vec![triple(pick.of(&leaves)), triple(pick.of(&leaves))];
        graph.push(triple(pick.of(&nested[0])));
        graph.push(triple(pick.of(nested.as_flattened())));
        for (profile, rdfs) in [(Profile::Rdf, false), (Profile::Rdfs, true)] {
            let done = complete(profile, &graph);
            let triples = done.triples.as_ref().expect("the triples");
            let found: BTreeSet<Fact> = triples.iter().map(|one| fact(&one)).collect();
            rebuilt += triples
                .iter()
                .filter(|one| matches!(one.object, Term::Built(_)))
                .count();
            let expected = canonical(&reference(rdfs, &graph));
            let found = canonical(&found);
            let missing: Vec<_> = expected.difference(&found).collect();
            let extra: Vec<_> = found.difference(&expected).collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{seed} {profile:?}: {missing:?} {extra:?}"
            );
        }
    }
    assert!(rebuilt > 0, "the graphs reach the rules under test");
}
