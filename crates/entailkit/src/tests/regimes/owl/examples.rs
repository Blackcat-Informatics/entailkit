// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Small RDF graphs for the rule families of OWL 2 Profiles, section 4.3.
//! A comma separates triples. An empty conclusion denotes a clash.

use super::{BTreeSet, Datatype, Graph, Profile, Rule, Term, fired, run, stated};

const EQUALITY: &[(Rule, &str, &str)] = &[
    (
        Rule::EqRef,
        "s p o",
        "s owl:sameAs s, p owl:sameAs p, o owl:sameAs o",
    ),
    (Rule::EqSym, "x owl:sameAs y", "y owl:sameAs x"),
    (
        Rule::EqTrans,
        "x owl:sameAs y, y owl:sameAs z",
        "x owl:sameAs z",
    ),
    (Rule::EqRepS, "s owl:sameAs x, s p o", "x p o"),
    (Rule::EqRepP, "p owl:sameAs q, s p o", "s q o"),
    (Rule::EqRepO, "o owl:sameAs x, s p o", "s p x"),
    (Rule::EqDiff1, "a owl:differentFrom b, a owl:sameAs b", ""),
    (
        Rule::EqDiff2,
        "d rdf:type owl:AllDifferent, d owl:members l, l rdf:first a, l rdf:rest m, m rdf:first b, m rdf:rest rdf:nil, a owl:sameAs b",
        "",
    ),
    (
        Rule::EqDiff3,
        "d rdf:type owl:AllDifferent, d owl:distinctMembers l, l rdf:first a, l rdf:rest m, m rdf:first b, m rdf:rest rdf:nil, a owl:sameAs b",
        "",
    ),
];

const PROPERTIES: &[(Rule, &str, &str)] = &[
    (Rule::PrpDom, "p rdfs:domain D, a p b", "a rdf:type D"),
    (Rule::PrpRng, "p rdfs:range R, a p b", "b rdf:type R"),
    (
        Rule::PrpFp,
        "p rdf:type owl:FunctionalProperty, a p b, a p c",
        "b owl:sameAs c",
    ),
    (
        Rule::PrpIfp,
        "p rdf:type owl:InverseFunctionalProperty, a p b, c p b",
        "a owl:sameAs c",
    ),
    (
        Rule::PrpIrp,
        "p rdf:type owl:IrreflexiveProperty, a p a",
        "",
    ),
    (
        Rule::PrpSymp,
        "p rdf:type owl:SymmetricProperty, a p b",
        "b p a",
    ),
    (
        Rule::PrpAsyp,
        "p rdf:type owl:AsymmetricProperty, a p b, b p a",
        "",
    ),
    (
        Rule::PrpTrp,
        "p rdf:type owl:TransitiveProperty, a p b, b p c",
        "a p c",
    ),
    (Rule::PrpSpo1, "p rdfs:subPropertyOf q, a p b", "a q b"),
    (
        Rule::PrpSpo2,
        "r owl:propertyChainAxiom l, l rdf:first p, l rdf:rest m, m rdf:first q, m rdf:rest rdf:nil, a p b, b q c",
        "a r c",
    ),
    (Rule::PrpEqp1, "p owl:equivalentProperty q, a p b", "a q b"),
    (Rule::PrpEqp2, "p owl:equivalentProperty q, a q b", "a p b"),
    (
        Rule::PrpPdw,
        "p owl:propertyDisjointWith q, a p b, a q b",
        "",
    ),
    (
        Rule::PrpAdp,
        "d rdf:type owl:AllDisjointProperties, d owl:members l, l rdf:first p, l rdf:rest m, m rdf:first q, m rdf:rest rdf:nil, a p b, a q b",
        "",
    ),
    (Rule::PrpInv1, "p owl:inverseOf q, a p b", "b q a"),
    (Rule::PrpInv2, "p owl:inverseOf q, a q b", "b p a"),
    (
        Rule::PrpKey,
        "D owl:hasKey l, l rdf:first p, l rdf:rest m, m rdf:first q, m rdf:rest rdf:nil, a rdf:type D, b rdf:type D, a p x, b p x, a q y, b q y",
        "a owl:sameAs b",
    ),
    (
        Rule::PrpNpa1,
        "n owl:sourceIndividual a, n owl:assertionProperty p, n owl:targetIndividual b, a p b",
        "",
    ),
    (
        Rule::PrpNpa2,
        r#"n owl:sourceIndividual a, n owl:assertionProperty p, n owl:targetValue "b", a p "b""#,
        "",
    ),
];

const CLASSES: &[(Rule, &str, &str)] = &[
    (Rule::ClsNothing2, "a rdf:type owl:Nothing", ""),
    (
        Rule::ClsInt1,
        "C owl:intersectionOf l, l rdf:first A, l rdf:rest m, m rdf:first B, m rdf:rest rdf:nil, x rdf:type A, x rdf:type B",
        "x rdf:type C",
    ),
    (
        Rule::ClsInt2,
        "C owl:intersectionOf l, l rdf:first A, l rdf:rest m, m rdf:first B, m rdf:rest rdf:nil, x rdf:type C",
        "x rdf:type A, x rdf:type B",
    ),
    (
        Rule::ClsUni,
        "C owl:unionOf l, l rdf:first A, l rdf:rest m, m rdf:first B, m rdf:rest rdf:nil, x rdf:type B",
        "x rdf:type C",
    ),
    (
        Rule::ClsCom,
        "A owl:complementOf B, x rdf:type A, x rdf:type B",
        "",
    ),
    (
        Rule::ClsSvf1,
        "C owl:onProperty p, C owl:someValuesFrom A, x p y, y rdf:type A",
        "x rdf:type C",
    ),
    (
        Rule::ClsSvf2,
        "C owl:onProperty p, C owl:someValuesFrom owl:Thing, x p y",
        "x rdf:type C",
    ),
    (
        Rule::ClsAvf,
        "C owl:onProperty p, C owl:allValuesFrom A, x p y, x rdf:type C",
        "y rdf:type A",
    ),
    (
        Rule::ClsHv1,
        "C owl:onProperty p, C owl:hasValue y, x rdf:type C",
        "x p y",
    ),
    (
        Rule::ClsHv2,
        "C owl:onProperty p, C owl:hasValue y, x p y",
        "x rdf:type C",
    ),
    (
        Rule::ClsMaxc1,
        "C owl:onProperty p, C owl:maxCardinality 00^^xsd:nonNegativeInteger, x rdf:type C, x p y",
        "",
    ),
    (
        Rule::ClsMaxc2,
        "C owl:onProperty p, C owl:maxCardinality 1^^xsd:nonNegativeInteger, x rdf:type C, x p y, x p z",
        "y owl:sameAs z",
    ),
    (
        Rule::ClsMaxqc1,
        "C owl:onProperty p, C owl:maxQualifiedCardinality 0^^xsd:nonNegativeInteger, C owl:onClass A, x rdf:type C, x p y, y rdf:type A",
        "",
    ),
    (
        Rule::ClsMaxqc2,
        "C owl:onProperty p, C owl:maxQualifiedCardinality 0^^xsd:nonNegativeInteger, C owl:onClass owl:Thing, x rdf:type C, x p y",
        "",
    ),
    (
        Rule::ClsMaxqc3,
        "C owl:onProperty p, C owl:maxQualifiedCardinality +01^^xsd:nonNegativeInteger, C owl:onClass A, x rdf:type C, x p y, y rdf:type A, x p z, z rdf:type A",
        "y owl:sameAs z",
    ),
    (
        Rule::ClsMaxqc4,
        "C owl:onProperty p, C owl:maxQualifiedCardinality 1^^xsd:nonNegativeInteger, C owl:onClass owl:Thing, x rdf:type C, x p y, x p z",
        "y owl:sameAs z",
    ),
    (
        Rule::ClsOo,
        "C owl:oneOf l, l rdf:first a, l rdf:rest m, m rdf:first b, m rdf:rest rdf:nil",
        "a rdf:type C, b rdf:type C",
    ),
    (
        Rule::CaxSco,
        "A rdfs:subClassOf B, x rdf:type A",
        "x rdf:type B",
    ),
    (
        Rule::CaxEqc1,
        "A owl:equivalentClass B, x rdf:type A",
        "x rdf:type B",
    ),
    (
        Rule::CaxEqc2,
        "A owl:equivalentClass B, x rdf:type B",
        "x rdf:type A",
    ),
    (
        Rule::CaxDw,
        "A owl:disjointWith B, x rdf:type A, x rdf:type B",
        "",
    ),
    (
        Rule::CaxAdc,
        "d rdf:type owl:AllDisjointClasses, d owl:members l, l rdf:first A, l rdf:rest m, m rdf:first B, m rdf:rest rdf:nil, x rdf:type A, x rdf:type B",
        "",
    ),
];

const SCHEMA: &[(Rule, &str, &str)] = &[
    (
        Rule::Rdfs6,
        "p rdf:type rdf:Property",
        "p rdfs:subPropertyOf p",
    ),
    (
        Rule::Rdfs8,
        "A rdf:type rdfs:Class",
        "A rdfs:subClassOf rdfs:Resource",
    ),
    (Rule::Rdfs10, "A rdf:type rdfs:Class", "A rdfs:subClassOf A"),
    (
        Rule::ScmCls,
        "A rdf:type owl:Class",
        "A rdfs:subClassOf A, A owl:equivalentClass A, A rdfs:subClassOf owl:Thing, owl:Nothing rdfs:subClassOf A",
    ),
    (
        Rule::ScmSco,
        "A rdfs:subClassOf B, B rdfs:subClassOf C",
        "A rdfs:subClassOf C",
    ),
    (
        Rule::ScmEqc1,
        "A owl:equivalentClass B",
        "A rdfs:subClassOf B, B rdfs:subClassOf A",
    ),
    (
        Rule::ScmEqc2,
        "A rdfs:subClassOf B, B rdfs:subClassOf A",
        "A owl:equivalentClass B",
    ),
    (
        Rule::ScmOp,
        "p rdf:type owl:ObjectProperty",
        "p rdfs:subPropertyOf p, p owl:equivalentProperty p",
    ),
    (
        Rule::ScmDp,
        "p rdf:type owl:DatatypeProperty",
        "p rdfs:subPropertyOf p, p owl:equivalentProperty p",
    ),
    (
        Rule::ScmSpo,
        "p rdfs:subPropertyOf q, q rdfs:subPropertyOf r",
        "p rdfs:subPropertyOf r",
    ),
    (
        Rule::ScmEqp1,
        "p owl:equivalentProperty q",
        "p rdfs:subPropertyOf q, q rdfs:subPropertyOf p",
    ),
    (
        Rule::ScmEqp2,
        "p rdfs:subPropertyOf q, q rdfs:subPropertyOf p",
        "p owl:equivalentProperty q",
    ),
    (
        Rule::ScmDom1,
        "p rdfs:domain A, A rdfs:subClassOf B",
        "p rdfs:domain B",
    ),
    (
        Rule::ScmDom2,
        "q rdfs:domain A, p rdfs:subPropertyOf q",
        "p rdfs:domain A",
    ),
    (
        Rule::ScmRng1,
        "p rdfs:range A, A rdfs:subClassOf B",
        "p rdfs:range B",
    ),
    (
        Rule::ScmRng2,
        "q rdfs:range A, p rdfs:subPropertyOf q",
        "p rdfs:range A",
    ),
    (
        Rule::ScmHv,
        "A owl:hasValue i, A owl:onProperty p, B owl:hasValue i, B owl:onProperty q, p rdfs:subPropertyOf q",
        "A rdfs:subClassOf B",
    ),
    (
        Rule::ScmSvf1,
        "A owl:someValuesFrom X, A owl:onProperty p, B owl:someValuesFrom Y, B owl:onProperty p, X rdfs:subClassOf Y",
        "A rdfs:subClassOf B",
    ),
    (
        Rule::ScmSvf2,
        "A owl:someValuesFrom X, A owl:onProperty p, B owl:someValuesFrom X, B owl:onProperty q, p rdfs:subPropertyOf q",
        "A rdfs:subClassOf B",
    ),
    (
        Rule::ScmAvf1,
        "A owl:allValuesFrom X, A owl:onProperty p, B owl:allValuesFrom Y, B owl:onProperty p, X rdfs:subClassOf Y",
        "A rdfs:subClassOf B",
    ),
    (
        Rule::ScmAvf2,
        "A owl:allValuesFrom X, A owl:onProperty p, B owl:allValuesFrom X, B owl:onProperty q, p rdfs:subPropertyOf q",
        "B rdfs:subClassOf A",
    ),
    (
        Rule::ScmInt,
        "C owl:intersectionOf l, l rdf:first A, l rdf:rest m, m rdf:first B, m rdf:rest rdf:nil",
        "C rdfs:subClassOf A, C rdfs:subClassOf B",
    ),
    (
        Rule::ScmUni,
        "C owl:unionOf l, l rdf:first A, l rdf:rest m, m rdf:first B, m rdf:rest rdf:nil",
        "A rdfs:subClassOf C, B rdfs:subClassOf C",
    ),
];

/// Check the specific consequence. A rule such as eq-ref can still
/// apply to unrelated terms after a premise disappears.
fn check(rule: Rule, premises: &str, conclusions: &str) {
    let graph = Graph::new(premises.split(", "));
    let expected = Graph::new(conclusions.split_terminator(", "));
    let triples = graph.triples();
    let done = run(Profile::OwlRl, &triples);
    assert!(fired(&done).iter().any(|&(r, _)| r == rule), "{rule}");
    if conclusions.is_empty() {
        assert_eq!(done.report.clash.unwrap().rule, rule);
        assert!(done.triples.is_none());
        for input in &triples {
            let terms = [input.subject, Term::Iri(input.predicate), input.object];
            assert!(
                done.report.matched.iter().any(|m| m.terms == terms),
                "{rule} misses {terms:?}"
            );
        }
    } else {
        let output = done.triples.unwrap();
        for row in expected.triples() {
            assert!(output.iter().any(|t| t == row), "{rule} misses {row:?}");
        }
    }
    for i in 0..triples.len() {
        let mut fewer = triples.clone();
        fewer.remove(i);
        let near = run(Profile::OwlRl, &fewer);
        let output = near.triples.expect("no clash on a proper subset");
        for row in expected.triples() {
            assert!(
                !output.iter().any(|t| t == row),
                "{rule} without premise {i}"
            );
        }
    }
}

#[test]
fn each_premise_is_necessary_for_the_conclusion_or_refusal() {
    let mut covered = BTreeSet::new();
    for group in [EQUALITY, PROPERTIES, CLASSES, SCHEMA] {
        for &(rule, premises, conclusions) in group {
            check(rule, premises, conclusions);
            covered.insert(rule);
        }
    }
    let empty = run(Profile::OwlRl, &[]);
    for (rule, count) in [
        (Rule::PrpAp, 9),
        (Rule::ClsThing, 1),
        (Rule::ClsNothing1, 1),
        (Rule::DtType1, 32),
    ] {
        assert!(fired(&empty).contains(&(rule, count)));
        covered.insert(rule);
    }
    let one = stated(Datatype::Integer, "1");
    let other = stated(Datatype::Integer, "01");
    let values = [
        one,
        super::Triple {
            predicate: "q",
            ..other
        },
    ];
    let typed = run(Profile::OwlRl, &values);
    let replaced = typed.triples.as_ref().unwrap();
    assert!(replaced.iter().any(|t| t == other));
    assert!(
        !run(Profile::OwlRl, &[one])
            .triples
            .unwrap()
            .iter()
            .any(|t| t == other)
    );
    for rule in [Rule::DtType2, Rule::DtEq] {
        assert!(!fired(&empty).iter().any(|&(r, _)| r == rule));
        assert!(fired(&typed).iter().any(|&(r, _)| r == rule));
        covered.insert(rule);
    }
    // The two literal clashes also require mutation of the checked proof.
    covered.extend([Rule::DtDiff, Rule::DtNotType]);
    assert_eq!(
        covered.into_iter().collect::<super::Vec<_>>(),
        Profile::OwlRl.rules()
    );
}

/// A cycle without a path to nil cannot witness a finite list. A repeated
/// value in two positions of a proper list violates `AllDifferent`.
#[test]
fn list_steps_need_a_finite_suffix_even_with_repeated_values() {
    let graph = Graph::new([
        "d rdf:type owl:AllDifferent",
        "d owl:members l",
        "l rdf:first a",
        "l rdf:rest m",
        "m rdf:first a",
        "m rdf:rest l",
    ]);
    let mut triples = graph.triples();
    assert!(run(Profile::OwlRl, &triples).triples.is_some());
    triples[5].object = Term::Iri("http://www.w3.org/1999/02/22-rdf-syntax-ns#nil");
    let done = run(Profile::OwlRl, &triples);
    assert_eq!(done.report.clash.unwrap().rule, Rule::EqDiff2);
}

#[test]
fn list_pairs_are_bounded_by_the_declared_lists() {
    use super::{Cancellation, Evaluation, RESOURCE, Regime, ResourceEnvelope, engine};
    use alloc::{format, string::String, vec::Vec};

    let mut lines = Vec::new();
    for i in 0..32 {
        lines.push(format!("l{i} rdf:first v{i}"));
        if i == 31 {
            lines.push(String::from("l31 rdf:rest rdf:nil"));
        } else {
            lines.push(format!("l{i} rdf:rest l{}", i + 1));
        }
    }
    // An ordinary list needs no pairs. A declared list needs only its
    // own pairs. Copying them to every prefix exceeds both grants.
    for facts in [1024, 4096] {
        if facts == 4096 {
            lines.push(String::from("d rdf:type owl:AllDifferent"));
            lines.push(String::from("d owl:members l0"));
            lines.push(String::from("v16 owl:sameAs v31"));
        }
        let graph = Graph::new(lines.iter().map(String::as_str));
        let triples = graph.triples();
        let regime = Regime {
            profile: Profile::OwlRl,
            resource: ResourceEnvelope { facts, ..RESOURCE },
        };
        let done = engine().materialize(&triples, &regime, &Cancellation::new());
        assert_eq!(done.report.evaluation, Evaluation::Completed);
        if facts == 4096 {
            assert_eq!(done.report.clash.unwrap().rule, Rule::EqDiff2);
        } else {
            assert!(done.triples.is_some());
        }
    }
}
