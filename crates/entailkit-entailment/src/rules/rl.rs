// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! OWL 2 Profiles, section 4.3, Tables 4 to 9.
//! <https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/>
//! Copyright © 2012 W3C® (MIT, ERCIM, Keio), All Rights Reserved.
//! <https://www.w3.org/copyright/software-license-2023/>
//!
//! The triple table and each auxiliary relation are ordinary signed
//! predicates. Only a complete proof of the violation relation, including
//! its empty table, covers every false head and the triples it depends on.

use super::{A, B, C, D, Mark, Relation, Rule, Slot, is, mark};
use entailkit_core::{KeySink, KeyWriter};

const E: Slot = Slot::Variable(4);
const F: Slot = Slot::Variable(5);
const G: Slot = Slot::Variable(6);

macro_rules! owl {
    ($local:literal) => {
        is(concat!("http://www.w3.org/2002/07/owl#", $local))
    };
}

const TYPE: Slot = is(rdf!("type"));
const NIL: Slot = is(rdf!("nil"));
const SAME: Slot = owl!("sameAs");
const SUB: Slot = is(rdfs!("subClassOf"));
const PROPERTY: Slot = is(rdfs!("subPropertyOf"));

pub(crate) const RULES: &[Rule] = &[
    Rule::Rdfs6,
    Rule::Rdfs8,
    Rule::Rdfs10,
    Rule::DtType1,
    Rule::DtType2,
    Rule::DtEq,
    Rule::DtDiff,
    Rule::DtNotType,
    Rule::EqRef,
    Rule::EqSym,
    Rule::EqTrans,
    Rule::EqRepS,
    Rule::EqRepP,
    Rule::EqRepO,
    Rule::EqDiff1,
    Rule::EqDiff2,
    Rule::EqDiff3,
    Rule::PrpAp,
    Rule::PrpDom,
    Rule::PrpRng,
    Rule::PrpFp,
    Rule::PrpIfp,
    Rule::PrpIrp,
    Rule::PrpSymp,
    Rule::PrpAsyp,
    Rule::PrpTrp,
    Rule::PrpSpo1,
    Rule::PrpSpo2,
    Rule::PrpEqp1,
    Rule::PrpEqp2,
    Rule::PrpPdw,
    Rule::PrpAdp,
    Rule::PrpInv1,
    Rule::PrpInv2,
    Rule::PrpKey,
    Rule::PrpNpa1,
    Rule::PrpNpa2,
    Rule::ClsThing,
    Rule::ClsNothing1,
    Rule::ClsNothing2,
    Rule::ClsInt1,
    Rule::ClsInt2,
    Rule::ClsUni,
    Rule::ClsCom,
    Rule::ClsSvf1,
    Rule::ClsSvf2,
    Rule::ClsAvf,
    Rule::ClsHv1,
    Rule::ClsHv2,
    Rule::ClsMaxc1,
    Rule::ClsMaxc2,
    Rule::ClsMaxqc1,
    Rule::ClsMaxqc2,
    Rule::ClsMaxqc3,
    Rule::ClsMaxqc4,
    Rule::ClsOo,
    Rule::CaxSco,
    Rule::CaxEqc1,
    Rule::CaxEqc2,
    Rule::CaxDw,
    Rule::CaxAdc,
    Rule::ScmCls,
    Rule::ScmSco,
    Rule::ScmEqc1,
    Rule::ScmEqc2,
    Rule::ScmOp,
    Rule::ScmDp,
    Rule::ScmSpo,
    Rule::ScmEqp1,
    Rule::ScmEqp2,
    Rule::ScmDom1,
    Rule::ScmDom2,
    Rule::ScmRng1,
    Rule::ScmRng2,
    Rule::ScmHv,
    Rule::ScmSvf1,
    Rule::ScmSvf2,
    Rule::ScmAvf1,
    Rule::ScmAvf2,
    Rule::ScmInt,
    Rule::ScmUni,
];

pub(crate) struct Law {
    /// A helper has no conclusion of its own in the report.
    pub(crate) rule: Option<Rule>,
    pub(crate) body: &'static [Mark],
    pub(crate) head: Mark,
}

impl Law {
    pub(crate) fn width(&self) -> u32 {
        self.body
            .iter()
            .flat_map(|m| m.slots)
            .filter_map(|s| match s {
                Slot::Variable(n) => Some(n + 1),
                Slot::Iri(_) => None,
            })
            .max()
            .unwrap_or(0)
    }
}

pub(super) fn identify<S: KeySink>(key: &mut KeyWriter<S>) {
    key.text(super::SPECIFICATION)
        .text("rl-value-digits-v1")
        .uint(LAWS.len() as u64);
    for law in LAWS {
        key.text(law.rule.map_or("", Rule::id))
            .uint(law.body.len() as u64);
        for atom in law.body.iter().chain([&law.head]) {
            key.text(atom.relation.name()).uint(atom.slots.len() as u64);
            for slot in atom.slots {
                slot.write(key);
            }
        }
    }
}

const fn triple(row: &'static [Slot; 3]) -> Mark {
    mark(Relation::Triple, row)
}

const fn helper(body: &'static [Mark], head: Mark) -> Law {
    Law {
        rule: None,
        body,
        head,
    }
}

const fn infer(rule: Rule, body: &'static [Mark], head: Mark) -> Law {
    Law {
        rule: Some(rule),
        body,
        head,
    }
}

// A violation has one ground row per rule. Distinct clashes never
// compete for the same derivation, even if they share a premise.
macro_rules! refuse {
    ($rule:ident, $name:literal, $body:expr $(,)?) => {
        infer(
            Rule::$rule,
            $body,
            mark(
                Relation::Violation,
                &[is(concat!(
                    "https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/#",
                    $name
                ))],
            ),
        )
    };
}

pub(crate) const LAWS: &[Law] = &[
    // A cell becomes a list item only on a path to rdf:nil. The two
    // positions of a pair need distinct steps, even for equal values.
    helper(
        &[
            triple(&[A, is(rdf!("first")), B]),
            triple(&[A, is(rdf!("rest")), C]),
        ],
        mark(Relation::Cell, &[A, B, C]),
    ),
    // Carry the declared root along a path. Only that root gets pairs.
    // The first position chooses a cell and the second belongs to its
    // finite tail, so coincident values still witness distinct positions.
    helper(
        &[
            triple(&[A, TYPE, owl!("AllDifferent")]),
            triple(&[A, owl!("members"), B]),
        ],
        mark(Relation::PairAt, &[B, B]),
    ),
    helper(
        &[
            triple(&[A, TYPE, owl!("AllDifferent")]),
            triple(&[A, owl!("distinctMembers"), B]),
        ],
        mark(Relation::PairAt, &[B, B]),
    ),
    helper(
        &[
            triple(&[A, TYPE, owl!("AllDisjointProperties")]),
            triple(&[A, owl!("members"), B]),
        ],
        mark(Relation::PairAt, &[B, B]),
    ),
    helper(
        &[
            triple(&[A, TYPE, owl!("AllDisjointClasses")]),
            triple(&[A, owl!("members"), B]),
        ],
        mark(Relation::PairAt, &[B, B]),
    ),
    helper(
        &[
            mark(Relation::PairAt, &[A, B]),
            mark(Relation::Cell, &[B, C, D]),
        ],
        mark(Relation::PairAt, &[A, D]),
    ),
    helper(
        &[
            mark(Relation::PairAt, &[A, B]),
            mark(Relation::Cell, &[B, C, D]),
            mark(Relation::Item, &[D, E]),
        ],
        mark(Relation::Pair, &[A, C, E]),
    ),
    // Only list operations that read individual members need a table
    // of items. Build it backwards from rdf:nil on the selected lists.
    helper(
        &[mark(Relation::PairAt, &[A, B])],
        mark(Relation::ItemList, &[B]),
    ),
    helper(
        &[mark(Relation::ClassList, &[A])],
        mark(Relation::ItemList, &[A]),
    ),
    helper(
        &[triple(&[A, owl!("oneOf"), B])],
        mark(Relation::ItemList, &[B]),
    ),
    helper(
        &[triple(&[A, owl!("unionOf"), B])],
        mark(Relation::ItemList, &[B]),
    ),
    helper(
        &[
            mark(Relation::ItemList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
        ],
        mark(Relation::ItemList, &[C]),
    ),
    helper(
        &[
            mark(Relation::ItemList, &[A]),
            mark(Relation::Cell, &[A, B, NIL]),
        ],
        mark(Relation::Item, &[A, B]),
    ),
    helper(
        &[
            mark(Relation::ItemList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
            mark(Relation::Item, &[C, D]),
        ],
        mark(Relation::Item, &[A, B]),
    ),
    helper(
        &[
            mark(Relation::ItemList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
            mark(Relation::Item, &[C, D]),
        ],
        mark(Relation::Item, &[A, D]),
    ),
    // Start each recursive application at a declared list. A proof of
    // a path, intersection or common key uses one choice at each step.
    helper(
        &[triple(&[A, owl!("propertyChainAxiom"), B])],
        mark(Relation::PathList, &[B]),
    ),
    helper(
        &[
            mark(Relation::PathList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
        ],
        mark(Relation::PathList, &[C]),
    ),
    helper(
        &[triple(&[A, owl!("intersectionOf"), B])],
        mark(Relation::ClassList, &[B]),
    ),
    helper(
        &[
            mark(Relation::ClassList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
        ],
        mark(Relation::ClassList, &[C]),
    ),
    helper(
        &[triple(&[A, owl!("hasKey"), B])],
        mark(Relation::KeyList, &[B]),
    ),
    helper(
        &[
            mark(Relation::KeyList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
        ],
        mark(Relation::KeyList, &[C]),
    ),
    helper(
        &[
            mark(Relation::PathList, &[A]),
            mark(Relation::Cell, &[A, B, NIL]),
            triple(&[C, B, D]),
        ],
        mark(Relation::Chain, &[A, C, D]),
    ),
    helper(
        &[
            mark(Relation::PathList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
            triple(&[D, B, E]),
            mark(Relation::Chain, &[C, E, F]),
        ],
        mark(Relation::Chain, &[A, D, F]),
    ),
    helper(
        &[
            mark(Relation::ClassList, &[A]),
            mark(Relation::Cell, &[A, B, NIL]),
            triple(&[C, TYPE, B]),
        ],
        mark(Relation::Every, &[A, C]),
    ),
    helper(
        &[
            mark(Relation::ClassList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
            mark(Relation::Every, &[C, D]),
            triple(&[D, TYPE, B]),
        ],
        mark(Relation::Every, &[A, D]),
    ),
    helper(
        &[
            mark(Relation::KeyList, &[A]),
            mark(Relation::Cell, &[A, B, NIL]),
            triple(&[C, B, D]),
            triple(&[E, B, D]),
        ],
        mark(Relation::Common, &[A, C, E]),
    ),
    helper(
        &[
            mark(Relation::KeyList, &[A]),
            mark(Relation::Cell, &[A, B, C]),
            mark(Relation::Common, &[C, D, E]),
            triple(&[D, B, F]),
            triple(&[E, B, F]),
        ],
        mark(Relation::Common, &[A, D, E]),
    ),
    // Table 4. Bind the original triple before looking up a replacement.
    infer(Rule::EqRef, &[triple(&[A, B, C])], triple(&[A, SAME, A])),
    infer(Rule::EqRef, &[triple(&[A, B, C])], triple(&[B, SAME, B])),
    infer(Rule::EqRef, &[triple(&[A, B, C])], triple(&[C, SAME, C])),
    infer(Rule::EqSym, &[triple(&[A, SAME, B])], triple(&[B, SAME, A])),
    infer(
        Rule::EqTrans,
        &[triple(&[A, SAME, B]), triple(&[B, SAME, C])],
        triple(&[A, SAME, C]),
    ),
    infer(
        Rule::EqRepS,
        &[triple(&[A, B, C]), triple(&[A, SAME, D])],
        triple(&[D, B, C]),
    ),
    infer(
        Rule::EqRepP,
        &[triple(&[A, B, C]), triple(&[B, SAME, D])],
        triple(&[A, D, C]),
    ),
    infer(
        Rule::EqRepO,
        &[triple(&[A, B, C]), triple(&[C, SAME, D])],
        triple(&[A, B, D]),
    ),
    refuse!(
        EqDiff1,
        "eq-diff1",
        &[
            triple(&[A, SAME, B]),
            triple(&[A, owl!("differentFrom"), B])
        ]
    ),
    refuse!(
        EqDiff2,
        "eq-diff2",
        &[
            triple(&[A, TYPE, owl!("AllDifferent")]),
            triple(&[A, owl!("members"), B]),
            mark(Relation::Pair, &[B, C, D]),
            triple(&[C, SAME, D])
        ]
    ),
    refuse!(
        EqDiff3,
        "eq-diff3",
        &[
            triple(&[A, TYPE, owl!("AllDifferent")]),
            triple(&[A, owl!("distinctMembers"), B]),
            mark(Relation::Pair, &[B, C, D]),
            triple(&[C, SAME, D])
        ]
    ),
    // Table 5. The nine built-in annotation properties.
    infer(
        Rule::PrpAp,
        &[],
        triple(&[is(rdfs!("label")), TYPE, owl!("AnnotationProperty")]),
    ),
    infer(
        Rule::PrpAp,
        &[],
        triple(&[is(rdfs!("comment")), TYPE, owl!("AnnotationProperty")]),
    ),
    infer(
        Rule::PrpAp,
        &[],
        triple(&[is(rdfs!("seeAlso")), TYPE, owl!("AnnotationProperty")]),
    ),
    infer(
        Rule::PrpAp,
        &[],
        triple(&[is(rdfs!("isDefinedBy")), TYPE, owl!("AnnotationProperty")]),
    ),
    infer(
        Rule::PrpAp,
        &[],
        triple(&[owl!("deprecated"), TYPE, owl!("AnnotationProperty")]),
    ),
    infer(
        Rule::PrpAp,
        &[],
        triple(&[owl!("versionInfo"), TYPE, owl!("AnnotationProperty")]),
    ),
    infer(
        Rule::PrpAp,
        &[],
        triple(&[owl!("priorVersion"), TYPE, owl!("AnnotationProperty")]),
    ),
    infer(
        Rule::PrpAp,
        &[],
        triple(&[
            owl!("backwardCompatibleWith"),
            TYPE,
            owl!("AnnotationProperty"),
        ]),
    ),
    infer(
        Rule::PrpAp,
        &[],
        triple(&[owl!("incompatibleWith"), TYPE, owl!("AnnotationProperty")]),
    ),
    infer(
        Rule::PrpDom,
        &[triple(&[A, is(rdfs!("domain")), B]), triple(&[C, A, D])],
        triple(&[C, TYPE, B]),
    ),
    infer(
        Rule::PrpRng,
        &[triple(&[A, is(rdfs!("range")), B]), triple(&[C, A, D])],
        triple(&[D, TYPE, B]),
    ),
    infer(
        Rule::PrpFp,
        &[
            triple(&[A, TYPE, owl!("FunctionalProperty")]),
            triple(&[B, A, C]),
            triple(&[B, A, D]),
        ],
        triple(&[C, SAME, D]),
    ),
    infer(
        Rule::PrpIfp,
        &[
            triple(&[A, TYPE, owl!("InverseFunctionalProperty")]),
            triple(&[B, A, C]),
            triple(&[D, A, C]),
        ],
        triple(&[B, SAME, D]),
    ),
    refuse!(
        PrpIrp,
        "prp-irp",
        &[
            triple(&[A, TYPE, owl!("IrreflexiveProperty")]),
            triple(&[B, A, B])
        ]
    ),
    infer(
        Rule::PrpSymp,
        &[
            triple(&[A, TYPE, owl!("SymmetricProperty")]),
            triple(&[B, A, C]),
        ],
        triple(&[C, A, B]),
    ),
    refuse!(
        PrpAsyp,
        "prp-asyp",
        &[
            triple(&[A, TYPE, owl!("AsymmetricProperty")]),
            triple(&[B, A, C]),
            triple(&[C, A, B])
        ]
    ),
    infer(
        Rule::PrpTrp,
        &[
            triple(&[A, TYPE, owl!("TransitiveProperty")]),
            triple(&[B, A, C]),
            triple(&[C, A, D]),
        ],
        triple(&[B, A, D]),
    ),
    infer(
        Rule::PrpSpo1,
        &[triple(&[A, PROPERTY, B]), triple(&[C, A, D])],
        triple(&[C, B, D]),
    ),
    infer(
        Rule::PrpSpo2,
        &[
            triple(&[A, owl!("propertyChainAxiom"), B]),
            mark(Relation::Chain, &[B, C, D]),
        ],
        triple(&[C, A, D]),
    ),
    infer(
        Rule::PrpEqp1,
        &[
            triple(&[A, owl!("equivalentProperty"), B]),
            triple(&[C, A, D]),
        ],
        triple(&[C, B, D]),
    ),
    infer(
        Rule::PrpEqp2,
        &[
            triple(&[A, owl!("equivalentProperty"), B]),
            triple(&[C, B, D]),
        ],
        triple(&[C, A, D]),
    ),
    refuse!(
        PrpPdw,
        "prp-pdw",
        &[
            triple(&[A, owl!("propertyDisjointWith"), B]),
            triple(&[C, A, D]),
            triple(&[C, B, D])
        ]
    ),
    refuse!(
        PrpAdp,
        "prp-adp",
        &[
            triple(&[A, TYPE, owl!("AllDisjointProperties")]),
            triple(&[A, owl!("members"), B]),
            mark(Relation::Pair, &[B, C, D]),
            triple(&[E, C, F]),
            triple(&[E, D, F])
        ]
    ),
    infer(
        Rule::PrpInv1,
        &[triple(&[A, owl!("inverseOf"), B]), triple(&[C, A, D])],
        triple(&[D, B, C]),
    ),
    infer(
        Rule::PrpInv2,
        &[triple(&[A, owl!("inverseOf"), B]), triple(&[C, B, D])],
        triple(&[D, A, C]),
    ),
    infer(
        Rule::PrpKey,
        &[
            triple(&[A, owl!("hasKey"), B]),
            mark(Relation::Common, &[B, C, D]),
            triple(&[C, TYPE, A]),
            triple(&[D, TYPE, A]),
        ],
        triple(&[C, SAME, D]),
    ),
    refuse!(
        PrpNpa1,
        "prp-npa1",
        &[
            triple(&[A, owl!("sourceIndividual"), B]),
            triple(&[A, owl!("assertionProperty"), C]),
            triple(&[A, owl!("targetIndividual"), D]),
            triple(&[B, C, D])
        ]
    ),
    refuse!(
        PrpNpa2,
        "prp-npa2",
        &[
            triple(&[A, owl!("sourceIndividual"), B]),
            triple(&[A, owl!("assertionProperty"), C]),
            triple(&[A, owl!("targetValue"), D]),
            triple(&[B, C, D])
        ]
    ),
    // Table 6. Cardinalities compare by integer value, preserving each term.
    infer(
        Rule::ClsThing,
        &[],
        triple(&[owl!("Thing"), TYPE, owl!("Class")]),
    ),
    infer(
        Rule::ClsNothing1,
        &[],
        triple(&[owl!("Nothing"), TYPE, owl!("Class")]),
    ),
    refuse!(
        ClsNothing2,
        "cls-nothing2",
        &[triple(&[A, TYPE, owl!("Nothing")])]
    ),
    infer(
        Rule::ClsInt1,
        &[
            triple(&[A, owl!("intersectionOf"), B]),
            mark(Relation::Every, &[B, C]),
        ],
        triple(&[C, TYPE, A]),
    ),
    infer(
        Rule::ClsInt2,
        &[
            triple(&[A, owl!("intersectionOf"), B]),
            mark(Relation::Item, &[B, C]),
            triple(&[D, TYPE, A]),
        ],
        triple(&[D, TYPE, C]),
    ),
    infer(
        Rule::ClsUni,
        &[
            triple(&[A, owl!("unionOf"), B]),
            mark(Relation::Item, &[B, C]),
            triple(&[D, TYPE, C]),
        ],
        triple(&[D, TYPE, A]),
    ),
    refuse!(
        ClsCom,
        "cls-com",
        &[
            triple(&[A, owl!("complementOf"), B]),
            triple(&[C, TYPE, A]),
            triple(&[C, TYPE, B])
        ]
    ),
    infer(
        Rule::ClsSvf1,
        &[
            triple(&[A, owl!("someValuesFrom"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, C, E]),
            triple(&[E, TYPE, B]),
        ],
        triple(&[D, TYPE, A]),
    ),
    infer(
        Rule::ClsSvf2,
        &[
            triple(&[A, owl!("someValuesFrom"), owl!("Thing")]),
            triple(&[A, owl!("onProperty"), B]),
            triple(&[C, B, D]),
        ],
        triple(&[C, TYPE, A]),
    ),
    infer(
        Rule::ClsAvf,
        &[
            triple(&[A, owl!("allValuesFrom"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, TYPE, A]),
            triple(&[D, C, E]),
        ],
        triple(&[E, TYPE, B]),
    ),
    infer(
        Rule::ClsHv1,
        &[
            triple(&[A, owl!("hasValue"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, TYPE, A]),
        ],
        triple(&[D, C, B]),
    ),
    infer(
        Rule::ClsHv2,
        &[
            triple(&[A, owl!("hasValue"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, C, B]),
        ],
        triple(&[D, TYPE, A]),
    ),
    refuse!(
        ClsMaxc1,
        "cls-maxc1",
        &[
            triple(&[A, owl!("maxCardinality"), E]),
            mark(Relation::CardinalityZero, &[E]),
            triple(&[A, owl!("onProperty"), B]),
            triple(&[C, TYPE, A]),
            triple(&[C, B, D])
        ]
    ),
    infer(
        Rule::ClsMaxc2,
        &[
            triple(&[A, owl!("maxCardinality"), F]),
            mark(Relation::CardinalityOne, &[F]),
            triple(&[A, owl!("onProperty"), B]),
            triple(&[C, TYPE, A]),
            triple(&[C, B, D]),
            triple(&[C, B, E]),
        ],
        triple(&[D, SAME, E]),
    ),
    refuse!(
        ClsMaxqc1,
        "cls-maxqc1",
        &[
            triple(&[A, owl!("maxQualifiedCardinality"), F]),
            mark(Relation::CardinalityZero, &[F]),
            triple(&[A, owl!("onProperty"), B]),
            triple(&[A, owl!("onClass"), C]),
            triple(&[D, TYPE, A]),
            triple(&[D, B, E]),
            triple(&[E, TYPE, C])
        ]
    ),
    refuse!(
        ClsMaxqc2,
        "cls-maxqc2",
        &[
            triple(&[A, owl!("maxQualifiedCardinality"), E]),
            mark(Relation::CardinalityZero, &[E]),
            triple(&[A, owl!("onProperty"), B]),
            triple(&[A, owl!("onClass"), owl!("Thing")]),
            triple(&[C, TYPE, A]),
            triple(&[C, B, D])
        ]
    ),
    infer(
        Rule::ClsMaxqc3,
        &[
            triple(&[A, owl!("maxQualifiedCardinality"), G]),
            mark(Relation::CardinalityOne, &[G]),
            triple(&[A, owl!("onProperty"), B]),
            triple(&[A, owl!("onClass"), C]),
            triple(&[D, TYPE, A]),
            triple(&[D, B, E]),
            triple(&[E, TYPE, C]),
            triple(&[D, B, F]),
            triple(&[F, TYPE, C]),
        ],
        triple(&[E, SAME, F]),
    ),
    infer(
        Rule::ClsMaxqc4,
        &[
            triple(&[A, owl!("maxQualifiedCardinality"), F]),
            mark(Relation::CardinalityOne, &[F]),
            triple(&[A, owl!("onProperty"), B]),
            triple(&[A, owl!("onClass"), owl!("Thing")]),
            triple(&[C, TYPE, A]),
            triple(&[C, B, D]),
            triple(&[C, B, E]),
        ],
        triple(&[D, SAME, E]),
    ),
    infer(
        Rule::ClsOo,
        &[
            triple(&[A, owl!("oneOf"), B]),
            mark(Relation::Item, &[B, C]),
        ],
        triple(&[C, TYPE, A]),
    ),
    // Table 7. Class axioms.
    infer(
        Rule::CaxSco,
        &[triple(&[A, SUB, B]), triple(&[C, TYPE, A])],
        triple(&[C, TYPE, B]),
    ),
    infer(
        Rule::CaxEqc1,
        &[
            triple(&[A, owl!("equivalentClass"), B]),
            triple(&[C, TYPE, A]),
        ],
        triple(&[C, TYPE, B]),
    ),
    infer(
        Rule::CaxEqc2,
        &[
            triple(&[A, owl!("equivalentClass"), B]),
            triple(&[C, TYPE, B]),
        ],
        triple(&[C, TYPE, A]),
    ),
    refuse!(
        CaxDw,
        "cax-dw",
        &[
            triple(&[A, owl!("disjointWith"), B]),
            triple(&[C, TYPE, A]),
            triple(&[C, TYPE, B])
        ]
    ),
    refuse!(
        CaxAdc,
        "cax-adc",
        &[
            triple(&[A, TYPE, owl!("AllDisjointClasses")]),
            triple(&[A, owl!("members"), B]),
            mark(Relation::Pair, &[B, C, D]),
            triple(&[E, TYPE, C]),
            triple(&[E, TYPE, D])
        ]
    ),
    // Table 8. Type and representative rules are shared with D. Compare
    // digits only after equality has bound both literals. Two numbers
    // differ exactly when their high or their low digits differ, and two
    // digits differ exactly when some bit does.
    infer(
        Rule::DtDiff,
        &[
            triple(&[A, SAME, B]),
            mark(Relation::Digits, &[A, C, D]),
            mark(Relation::Digits, &[B, E, F]),
            mark(Relation::Zero, &[C, G]),
            mark(Relation::One, &[E, G]),
        ],
        triple(&[A, owl!("differentFrom"), B]),
    ),
    infer(
        Rule::DtDiff,
        &[
            triple(&[A, SAME, B]),
            mark(Relation::Digits, &[A, C, D]),
            mark(Relation::Digits, &[B, E, F]),
            mark(Relation::One, &[C, G]),
            mark(Relation::Zero, &[E, G]),
        ],
        triple(&[A, owl!("differentFrom"), B]),
    ),
    infer(
        Rule::DtDiff,
        &[
            triple(&[A, SAME, B]),
            mark(Relation::Digits, &[A, C, D]),
            mark(Relation::Digits, &[B, E, F]),
            mark(Relation::Zero, &[D, G]),
            mark(Relation::One, &[F, G]),
        ],
        triple(&[A, owl!("differentFrom"), B]),
    ),
    infer(
        Rule::DtDiff,
        &[
            triple(&[A, SAME, B]),
            mark(Relation::Digits, &[A, C, D]),
            mark(Relation::Digits, &[B, E, F]),
            mark(Relation::One, &[D, G]),
            mark(Relation::Zero, &[F, G]),
        ],
        triple(&[A, owl!("differentFrom"), B]),
    ),
    refuse!(
        DtNotType,
        "dt-not-type",
        &[
            triple(&[A, TYPE, B]),
            mark(Relation::Kind, &[A, C]),
            mark(Relation::KindOutside, &[C, B])
        ]
    ),
    // Table 9. Schema vocabulary.
    infer(
        Rule::ScmCls,
        &[triple(&[A, TYPE, owl!("Class")])],
        triple(&[A, SUB, A]),
    ),
    infer(
        Rule::ScmCls,
        &[triple(&[A, TYPE, owl!("Class")])],
        triple(&[A, owl!("equivalentClass"), A]),
    ),
    infer(
        Rule::ScmCls,
        &[triple(&[A, TYPE, owl!("Class")])],
        triple(&[A, SUB, owl!("Thing")]),
    ),
    infer(
        Rule::ScmCls,
        &[triple(&[A, TYPE, owl!("Class")])],
        triple(&[owl!("Nothing"), SUB, A]),
    ),
    infer(
        Rule::ScmSco,
        &[triple(&[A, SUB, B]), triple(&[B, SUB, C])],
        triple(&[A, SUB, C]),
    ),
    infer(
        Rule::ScmEqc1,
        &[triple(&[A, owl!("equivalentClass"), B])],
        triple(&[A, SUB, B]),
    ),
    infer(
        Rule::ScmEqc1,
        &[triple(&[A, owl!("equivalentClass"), B])],
        triple(&[B, SUB, A]),
    ),
    infer(
        Rule::ScmEqc2,
        &[triple(&[A, SUB, B]), triple(&[B, SUB, A])],
        triple(&[A, owl!("equivalentClass"), B]),
    ),
    infer(
        Rule::ScmOp,
        &[triple(&[A, TYPE, owl!("ObjectProperty")])],
        triple(&[A, PROPERTY, A]),
    ),
    infer(
        Rule::ScmOp,
        &[triple(&[A, TYPE, owl!("ObjectProperty")])],
        triple(&[A, owl!("equivalentProperty"), A]),
    ),
    infer(
        Rule::ScmDp,
        &[triple(&[A, TYPE, owl!("DatatypeProperty")])],
        triple(&[A, PROPERTY, A]),
    ),
    infer(
        Rule::ScmDp,
        &[triple(&[A, TYPE, owl!("DatatypeProperty")])],
        triple(&[A, owl!("equivalentProperty"), A]),
    ),
    infer(
        Rule::ScmSpo,
        &[triple(&[A, PROPERTY, B]), triple(&[B, PROPERTY, C])],
        triple(&[A, PROPERTY, C]),
    ),
    infer(
        Rule::ScmEqp1,
        &[triple(&[A, owl!("equivalentProperty"), B])],
        triple(&[A, PROPERTY, B]),
    ),
    infer(
        Rule::ScmEqp1,
        &[triple(&[A, owl!("equivalentProperty"), B])],
        triple(&[B, PROPERTY, A]),
    ),
    infer(
        Rule::ScmEqp2,
        &[triple(&[A, PROPERTY, B]), triple(&[B, PROPERTY, A])],
        triple(&[A, owl!("equivalentProperty"), B]),
    ),
    infer(
        Rule::ScmDom1,
        &[triple(&[A, is(rdfs!("domain")), B]), triple(&[B, SUB, C])],
        triple(&[A, is(rdfs!("domain")), C]),
    ),
    infer(
        Rule::ScmDom2,
        &[
            triple(&[A, is(rdfs!("domain")), B]),
            triple(&[C, PROPERTY, A]),
        ],
        triple(&[C, is(rdfs!("domain")), B]),
    ),
    infer(
        Rule::ScmRng1,
        &[triple(&[A, is(rdfs!("range")), B]), triple(&[B, SUB, C])],
        triple(&[A, is(rdfs!("range")), C]),
    ),
    infer(
        Rule::ScmRng2,
        &[
            triple(&[A, is(rdfs!("range")), B]),
            triple(&[C, PROPERTY, A]),
        ],
        triple(&[C, is(rdfs!("range")), B]),
    ),
    infer(
        Rule::ScmHv,
        &[
            triple(&[A, owl!("hasValue"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, owl!("hasValue"), B]),
            triple(&[D, owl!("onProperty"), E]),
            triple(&[C, PROPERTY, E]),
        ],
        triple(&[A, SUB, D]),
    ),
    infer(
        Rule::ScmSvf1,
        &[
            triple(&[A, owl!("someValuesFrom"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, owl!("someValuesFrom"), E]),
            triple(&[D, owl!("onProperty"), C]),
            triple(&[B, SUB, E]),
        ],
        triple(&[A, SUB, D]),
    ),
    infer(
        Rule::ScmSvf2,
        &[
            triple(&[A, owl!("someValuesFrom"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, owl!("someValuesFrom"), B]),
            triple(&[D, owl!("onProperty"), E]),
            triple(&[C, PROPERTY, E]),
        ],
        triple(&[A, SUB, D]),
    ),
    infer(
        Rule::ScmAvf1,
        &[
            triple(&[A, owl!("allValuesFrom"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, owl!("allValuesFrom"), E]),
            triple(&[D, owl!("onProperty"), C]),
            triple(&[B, SUB, E]),
        ],
        triple(&[A, SUB, D]),
    ),
    infer(
        Rule::ScmAvf2,
        &[
            triple(&[A, owl!("allValuesFrom"), B]),
            triple(&[A, owl!("onProperty"), C]),
            triple(&[D, owl!("allValuesFrom"), B]),
            triple(&[D, owl!("onProperty"), E]),
            triple(&[C, PROPERTY, E]),
        ],
        triple(&[D, SUB, A]),
    ),
    infer(
        Rule::ScmInt,
        &[
            triple(&[A, owl!("intersectionOf"), B]),
            mark(Relation::Item, &[B, C]),
        ],
        triple(&[A, SUB, C]),
    ),
    infer(
        Rule::ScmUni,
        &[
            triple(&[A, owl!("unionOf"), B]),
            mark(Relation::Item, &[B, C]),
        ],
        triple(&[C, SUB, A]),
    ),
];
