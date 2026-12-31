// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The rules and the axioms of each profile, as data.

use core::fmt;

use entailkit_core::{Digest, Domain, KeySink, KeyWriter};
use entailkit_theories::{Datatype, PROFILES, SYNTAX};

/// The specification of the RDF and RDFS patterns and axiomatic triples.
pub const SPECIFICATION: &str = "https://www.w3.org/TR/2026/CRD-rdf12-semantics-20261217/";

/// The layout version of the key of a profile.
const VERSION: u8 = 1;

macro_rules! rdf {
    ($name:literal) => {
        concat!("http://www.w3.org/1999/02/22-rdf-syntax-ns#", $name)
    };
}
macro_rules! rdfs {
    ($name:literal) => {
        concat!("http://www.w3.org/2000/01/rdf-schema#", $name)
    };
}

pub(crate) mod rl;

/// What every `rdf:_n` starts with.
const MEMBER_PREFIX: &str = rdf!("_");

const TYPE: &str = rdf!("type");
const PROPERTY: &str = rdf!("Property");
const STATEMENT: &str = rdf!("Statement");
const LIST: &str = rdf!("List");
const SUBJECT: &str = rdf!("subject");
const PREDICATE: &str = rdf!("predicate");
const OBJECT: &str = rdf!("object");
const REIFIES: &str = rdf!("reifies");
const FIRST: &str = rdf!("first");
const REST: &str = rdf!("rest");
const VALUE: &str = rdf!("value");
/// The recognized datatypes.
const LANG_STRING: &str = rdf!("langString");
const DIR_LANG_STRING: &str = rdf!("dirLangString");
const STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
const DOMAIN: &str = rdfs!("domain");
const RANGE: &str = rdfs!("range");
const SUB_CLASS: &str = rdfs!("subClassOf");
const SUB_PROPERTY: &str = rdfs!("subPropertyOf");
const RESOURCE: &str = rdfs!("Resource");
const CLASS: &str = rdfs!("Class");
const LITERAL: &str = rdfs!("Literal");
const DATATYPE: &str = rdfs!("Datatype");
const PROPOSITION: &str = rdfs!("Proposition");
const CONTAINER: &str = rdfs!("Container");
const MEMBERSHIP: &str = rdfs!("ContainerMembershipProperty");
const MEMBER: &str = rdfs!("member");
const SEE_ALSO: &str = rdfs!("seeAlso");
const DEFINED_BY: &str = rdfs!("isDefinedBy");
const COMMENT: &str = rdfs!("comment");
const LABEL: &str = rdfs!("label");

/// A rule pattern of RDF 1.2 Semantics or OWL 2 Profiles.
///
/// `rdfs4` types the subject, the predicate and the object of a triple, and
/// `rdfs1` types each recognized datatype. Each is one rule under one name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// `rdfD1`: a literal of a recognized datatype has a node of that
    /// datatype. Each triple with the literal as its object also holds with
    /// the node in its place.
    RdfD1,
    /// `rdfD1a`: a recognized datatype has a node of it.
    RdfD1a,
    /// `rdfD2`: a predicate is a property, that of a triple term included.
    RdfD2,
    /// `rdfs1`: a recognized datatype is a datatype.
    Rdfs1,
    /// `rdfs2`: a subject is of the domain of its predicate.
    Rdfs2,
    /// `rdfs3`: an object is of the range of its predicate.
    Rdfs3,
    /// `rdfs4`: each term of a triple or of a triple term is a resource.
    Rdfs4,
    /// `rdfs5`: the subproperty relation is transitive.
    Rdfs5,
    /// `rdfs6`: a property is a subproperty of itself.
    Rdfs6,
    /// `rdfs7`: a triple holds with each superproperty of its predicate.
    Rdfs7,
    /// `rdfs8`: a class is a subclass of the class of resources.
    Rdfs8,
    /// `rdfs9`: a member of a class is a member of each superclass.
    Rdfs9,
    /// `rdfs10`: a class is a subclass of itself.
    Rdfs10,
    /// `rdfs11`: the subclass relation is transitive.
    Rdfs11,
    /// `rdfs12`: a container membership property is a subproperty of
    /// `rdfs:member`.
    Rdfs12,
    /// `rdfs13`: a datatype is a subclass of the class of literals.
    Rdfs13,
    /// `rdfs14`: a triple term has a node that is a proposition. Each
    /// triple with the triple term as its object also holds with the node in
    /// its place.
    Rdfs14,
    /// `rdfs14a`: some node is a proposition.
    Rdfs14a,
    /// Each supported datatype is an instance of `rdfs:Datatype`.
    DtType1,
    /// A literal has each supported type whose value space contains its value.
    DtType2,
    /// Literals with identical values share a representative.
    DtEq,
    /// Equated literals with distinct values differ.
    DtDiff,
    /// A literal typed outside its value space witnesses a contradiction.
    DtNotType,
    /// eq-ref of OWL 2 Profiles, section 4.3.
    EqRef,
    /// eq-sym of OWL 2 Profiles, section 4.3.
    EqSym,
    /// eq-trans of OWL 2 Profiles, section 4.3.
    EqTrans,
    /// eq-rep-s of OWL 2 Profiles, section 4.3.
    EqRepS,
    /// eq-rep-p of OWL 2 Profiles, section 4.3.
    EqRepP,
    /// eq-rep-o of OWL 2 Profiles, section 4.3.
    EqRepO,
    /// eq-diff1 of OWL 2 Profiles, section 4.3.
    EqDiff1,
    /// eq-diff2 of OWL 2 Profiles, section 4.3.
    EqDiff2,
    /// eq-diff3 of OWL 2 Profiles, section 4.3.
    EqDiff3,
    /// prp-ap of OWL 2 Profiles, section 4.3.
    PrpAp,
    /// prp-dom of OWL 2 Profiles, section 4.3.
    PrpDom,
    /// prp-rng of OWL 2 Profiles, section 4.3.
    PrpRng,
    /// prp-fp of OWL 2 Profiles, section 4.3.
    PrpFp,
    /// prp-ifp of OWL 2 Profiles, section 4.3.
    PrpIfp,
    /// prp-irp of OWL 2 Profiles, section 4.3.
    PrpIrp,
    /// prp-symp of OWL 2 Profiles, section 4.3.
    PrpSymp,
    /// prp-asyp of OWL 2 Profiles, section 4.3.
    PrpAsyp,
    /// prp-trp of OWL 2 Profiles, section 4.3.
    PrpTrp,
    /// prp-spo1 of OWL 2 Profiles, section 4.3.
    PrpSpo1,
    /// prp-spo2 of OWL 2 Profiles, section 4.3.
    PrpSpo2,
    /// prp-eqp1 of OWL 2 Profiles, section 4.3.
    PrpEqp1,
    /// prp-eqp2 of OWL 2 Profiles, section 4.3.
    PrpEqp2,
    /// prp-pdw of OWL 2 Profiles, section 4.3.
    PrpPdw,
    /// prp-adp of OWL 2 Profiles, section 4.3.
    PrpAdp,
    /// prp-inv1 of OWL 2 Profiles, section 4.3.
    PrpInv1,
    /// prp-inv2 of OWL 2 Profiles, section 4.3.
    PrpInv2,
    /// prp-key of OWL 2 Profiles, section 4.3.
    PrpKey,
    /// prp-npa1 of OWL 2 Profiles, section 4.3.
    PrpNpa1,
    /// prp-npa2 of OWL 2 Profiles, section 4.3.
    PrpNpa2,
    /// cls-thing of OWL 2 Profiles, section 4.3.
    ClsThing,
    /// cls-nothing1 of OWL 2 Profiles, section 4.3.
    ClsNothing1,
    /// cls-nothing2 of OWL 2 Profiles, section 4.3.
    ClsNothing2,
    /// cls-int1 of OWL 2 Profiles, section 4.3.
    ClsInt1,
    /// cls-int2 of OWL 2 Profiles, section 4.3.
    ClsInt2,
    /// cls-uni of OWL 2 Profiles, section 4.3.
    ClsUni,
    /// cls-com of OWL 2 Profiles, section 4.3.
    ClsCom,
    /// cls-svf1 of OWL 2 Profiles, section 4.3.
    ClsSvf1,
    /// cls-svf2 of OWL 2 Profiles, section 4.3.
    ClsSvf2,
    /// cls-avf of OWL 2 Profiles, section 4.3.
    ClsAvf,
    /// cls-hv1 of OWL 2 Profiles, section 4.3.
    ClsHv1,
    /// cls-hv2 of OWL 2 Profiles, section 4.3.
    ClsHv2,
    /// cls-maxc1 of OWL 2 Profiles, section 4.3.
    ClsMaxc1,
    /// cls-maxc2 of OWL 2 Profiles, section 4.3.
    ClsMaxc2,
    /// cls-maxqc1 of OWL 2 Profiles, section 4.3.
    ClsMaxqc1,
    /// cls-maxqc2 of OWL 2 Profiles, section 4.3.
    ClsMaxqc2,
    /// cls-maxqc3 of OWL 2 Profiles, section 4.3.
    ClsMaxqc3,
    /// cls-maxqc4 of OWL 2 Profiles, section 4.3.
    ClsMaxqc4,
    /// cls-oo of OWL 2 Profiles, section 4.3.
    ClsOo,
    /// cax-sco of OWL 2 Profiles, section 4.3.
    CaxSco,
    /// cax-eqc1 of OWL 2 Profiles, section 4.3.
    CaxEqc1,
    /// cax-eqc2 of OWL 2 Profiles, section 4.3.
    CaxEqc2,
    /// cax-dw of OWL 2 Profiles, section 4.3.
    CaxDw,
    /// cax-adc of OWL 2 Profiles, section 4.3.
    CaxAdc,
    /// scm-cls of OWL 2 Profiles, section 4.3.
    ScmCls,
    /// scm-sco of OWL 2 Profiles, section 4.3.
    ScmSco,
    /// scm-eqc1 of OWL 2 Profiles, section 4.3.
    ScmEqc1,
    /// scm-eqc2 of OWL 2 Profiles, section 4.3.
    ScmEqc2,
    /// scm-op of OWL 2 Profiles, section 4.3.
    ScmOp,
    /// scm-dp of OWL 2 Profiles, section 4.3.
    ScmDp,
    /// scm-spo of OWL 2 Profiles, section 4.3.
    ScmSpo,
    /// scm-eqp1 of OWL 2 Profiles, section 4.3.
    ScmEqp1,
    /// scm-eqp2 of OWL 2 Profiles, section 4.3.
    ScmEqp2,
    /// scm-dom1 of OWL 2 Profiles, section 4.3.
    ScmDom1,
    /// scm-dom2 of OWL 2 Profiles, section 4.3.
    ScmDom2,
    /// scm-rng1 of OWL 2 Profiles, section 4.3.
    ScmRng1,
    /// scm-rng2 of OWL 2 Profiles, section 4.3.
    ScmRng2,
    /// scm-hv of OWL 2 Profiles, section 4.3.
    ScmHv,
    /// scm-svf1 of OWL 2 Profiles, section 4.3.
    ScmSvf1,
    /// scm-svf2 of OWL 2 Profiles, section 4.3.
    ScmSvf2,
    /// scm-avf1 of OWL 2 Profiles, section 4.3.
    ScmAvf1,
    /// scm-avf2 of OWL 2 Profiles, section 4.3.
    ScmAvf2,
    /// scm-int of OWL 2 Profiles, section 4.3.
    ScmInt,
    /// scm-uni of OWL 2 Profiles, section 4.3.
    ScmUni,
}

impl Rule {
    /// The name of the rule in the specification.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "one specification identifier per rule"
    )]
    pub const fn id(self) -> &'static str {
        match self {
            Self::RdfD1 => "rdfD1",
            Self::RdfD1a => "rdfD1a",
            Self::RdfD2 => "rdfD2",
            Self::Rdfs1 => "rdfs1",
            Self::Rdfs2 => "rdfs2",
            Self::Rdfs3 => "rdfs3",
            Self::Rdfs4 => "rdfs4",
            Self::Rdfs5 => "rdfs5",
            Self::Rdfs6 => "rdfs6",
            Self::Rdfs7 => "rdfs7",
            Self::Rdfs8 => "rdfs8",
            Self::Rdfs9 => "rdfs9",
            Self::Rdfs10 => "rdfs10",
            Self::Rdfs11 => "rdfs11",
            Self::Rdfs12 => "rdfs12",
            Self::Rdfs13 => "rdfs13",
            Self::Rdfs14 => "rdfs14",
            Self::Rdfs14a => "rdfs14a",
            Self::DtType1 => "dt-type1",
            Self::DtType2 => "dt-type2",
            Self::DtEq => "dt-eq",
            Self::DtDiff => "dt-diff",
            Self::DtNotType => "dt-not-type",
            Self::EqRef => "eq-ref",
            Self::EqSym => "eq-sym",
            Self::EqTrans => "eq-trans",
            Self::EqRepS => "eq-rep-s",
            Self::EqRepP => "eq-rep-p",
            Self::EqRepO => "eq-rep-o",
            Self::EqDiff1 => "eq-diff1",
            Self::EqDiff2 => "eq-diff2",
            Self::EqDiff3 => "eq-diff3",
            Self::PrpAp => "prp-ap",
            Self::PrpDom => "prp-dom",
            Self::PrpRng => "prp-rng",
            Self::PrpFp => "prp-fp",
            Self::PrpIfp => "prp-ifp",
            Self::PrpIrp => "prp-irp",
            Self::PrpSymp => "prp-symp",
            Self::PrpAsyp => "prp-asyp",
            Self::PrpTrp => "prp-trp",
            Self::PrpSpo1 => "prp-spo1",
            Self::PrpSpo2 => "prp-spo2",
            Self::PrpEqp1 => "prp-eqp1",
            Self::PrpEqp2 => "prp-eqp2",
            Self::PrpPdw => "prp-pdw",
            Self::PrpAdp => "prp-adp",
            Self::PrpInv1 => "prp-inv1",
            Self::PrpInv2 => "prp-inv2",
            Self::PrpKey => "prp-key",
            Self::PrpNpa1 => "prp-npa1",
            Self::PrpNpa2 => "prp-npa2",
            Self::ClsThing => "cls-thing",
            Self::ClsNothing1 => "cls-nothing1",
            Self::ClsNothing2 => "cls-nothing2",
            Self::ClsInt1 => "cls-int1",
            Self::ClsInt2 => "cls-int2",
            Self::ClsUni => "cls-uni",
            Self::ClsCom => "cls-com",
            Self::ClsSvf1 => "cls-svf1",
            Self::ClsSvf2 => "cls-svf2",
            Self::ClsAvf => "cls-avf",
            Self::ClsHv1 => "cls-hv1",
            Self::ClsHv2 => "cls-hv2",
            Self::ClsMaxc1 => "cls-maxc1",
            Self::ClsMaxc2 => "cls-maxc2",
            Self::ClsMaxqc1 => "cls-maxqc1",
            Self::ClsMaxqc2 => "cls-maxqc2",
            Self::ClsMaxqc3 => "cls-maxqc3",
            Self::ClsMaxqc4 => "cls-maxqc4",
            Self::ClsOo => "cls-oo",
            Self::CaxSco => "cax-sco",
            Self::CaxEqc1 => "cax-eqc1",
            Self::CaxEqc2 => "cax-eqc2",
            Self::CaxDw => "cax-dw",
            Self::CaxAdc => "cax-adc",
            Self::ScmCls => "scm-cls",
            Self::ScmSco => "scm-sco",
            Self::ScmEqc1 => "scm-eqc1",
            Self::ScmEqc2 => "scm-eqc2",
            Self::ScmOp => "scm-op",
            Self::ScmDp => "scm-dp",
            Self::ScmSpo => "scm-spo",
            Self::ScmEqp1 => "scm-eqp1",
            Self::ScmEqp2 => "scm-eqp2",
            Self::ScmDom1 => "scm-dom1",
            Self::ScmDom2 => "scm-dom2",
            Self::ScmRng1 => "scm-rng1",
            Self::ScmRng2 => "scm-rng2",
            Self::ScmHv => "scm-hv",
            Self::ScmSvf1 => "scm-svf1",
            Self::ScmSvf2 => "scm-svf2",
            Self::ScmAvf1 => "scm-avf1",
            Self::ScmAvf2 => "scm-avf2",
            Self::ScmInt => "scm-int",
            Self::ScmUni => "scm-uni",
        }
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.id())
    }
}

/// One place of a pattern.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Slot {
    /// A variable of the clause, by number.
    Variable(u32),
    /// An identifier.
    Iri(&'static str),
}

impl Slot {
    fn write<S: KeySink>(self, key: &mut KeyWriter<S>) {
        match self {
            Self::Variable(variable) => key.uint(0).uint(u64::from(variable)),
            Self::Iri(name) => key.uint(1).text(name),
        };
    }
}

/// A triple pattern: subject, predicate and object.
pub(crate) type Pattern = [Slot; 3];

/// A relation beside that of the triples. It records why a node is there,
/// and no output holds a row of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Relation {
    /// A literal of a recognized datatype that has a node, and the datatype.
    /// The program states these rows, and no rule concludes one.
    Literal,
    /// The literal and the node that was created for it.
    LiteralNode,
    /// A triple term that has a node. The program states these rows, and no
    /// rule concludes one.
    TripleTerm,
    /// The triple term and the node that was created for it.
    TripleTermNode,
    /// A triple term that appears in the graph, inside another one included,
    /// with its subject, its predicate and its object. The program states
    /// these rows, and no rule concludes one.
    TripleTermParts,
    /// A triple term of the graph, and the triple term with the node of a
    /// literal in place of the literal inside it.
    LiteralImage,
    /// A triple term of the graph, and the triple term with the node of a
    /// triple term in place of the triple term inside it.
    TripleTermImage,
    /// The datatype and the node that was created for it.
    DatatypeNode,
    /// The node that was created as a proposition.
    PropositionNode,
    /// A literal and the kind of its value. Values of one kind are known to
    /// belong to the same datatypes of the map and, under OWL RL, to lie
    /// outside the same ones.
    Kind,
    /// A kind and a datatype whose value space contains its values.
    KindMember,
    /// A literal and the first term of its value in content order.
    Representative,
    Triple,
    Violation,
    /// A kind and a datatype whose value space is known to contain none of
    /// its values.
    KindOutside,
    /// A literal and the high and the low digit of the number of its value.
    Digits,
    /// A digit and the place of a bit that is zero in it.
    Zero,
    /// A digit and the place of a bit that is one in it.
    One,
    CardinalityZero,
    CardinalityOne,
    PairAt,
    ItemList,
    Cell,
    Item,
    Pair,
    Chain,
    Every,
    Common,
    KeyList,
    PathList,
    ClassList,
}

impl Relation {
    /// The name of the relation in a theory. No name of a constant is equal
    /// to it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Literal => "literal",
            Self::LiteralNode => "literal-node",
            Self::TripleTerm => "triple-term",
            Self::TripleTermNode => "triple-term-node",
            Self::TripleTermParts => "triple-term-parts",
            Self::LiteralImage => "literal-image",
            Self::TripleTermImage => "triple-term-image",
            Self::DatatypeNode => "datatype-node",
            Self::PropositionNode => "proposition-node",
            Self::Kind => "value-kind",
            Self::KindMember => "kind-member",
            Self::Representative => "value-representative",
            Self::Triple => "triple",
            Self::Violation => "rl-violation",
            Self::KindOutside => "kind-outside",
            Self::Digits => "value-digits",
            Self::Zero => "digit-zero",
            Self::One => "digit-one",
            Self::CardinalityZero => "cardinality-zero",
            Self::CardinalityOne => "cardinality-one",
            Self::PairAt => "pair-at",
            Self::ItemList => "item-list",
            Self::Cell => "list-cell",
            Self::Item => "list-item",
            Self::Pair => "list-pair",
            Self::Chain => "property-path",
            Self::Every => "intersection-member",
            Self::Common => "shared-key",
            Self::KeyList => "key-list",
            Self::PathList => "path-list",
            Self::ClassList => "class-list",
        }
    }

    /// Whether the program states the rows and no rule may conclude one.
    pub(crate) const fn is_stated(self) -> bool {
        matches!(
            self,
            Self::Literal
                | Self::TripleTerm
                | Self::TripleTermParts
                | Self::Kind
                | Self::KindMember
                | Self::Representative
                | Self::KindOutside
                | Self::Digits
                | Self::Zero
                | Self::One
                | Self::CardinalityZero
                | Self::CardinalityOne
        )
    }
}

/// A row of a relation beside that of the triples.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    pub(crate) relation: Relation,
    pub(crate) slots: &'static [Slot],
}

/// A clause of a program. A rule of the specification is one clause or more.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Clause {
    /// The rule the clause states.
    pub(crate) rule: Rule,
    /// The premises that are triples.
    pub(crate) body: &'static [Pattern],
    /// The premises beside them, which come last. The premises name the
    /// variables of the clause from zero with no gap.
    pub(crate) beside: &'static [Mark],
    /// The conclusion. It names only variables of the premises and the node
    /// that the clause creates.
    pub(crate) head: Pattern,
    /// For a clause that creates a node, the row that holds with the
    /// conclusion of the same node. The node is the last variable, and no
    /// premise names it. The row names what the node is created for, so a
    /// node that has the type of the conclusion for another reason does not
    /// take its place.
    pub(crate) node: Option<Mark>,
}

impl Clause {
    /// The number of variables.
    pub(crate) fn width(&self) -> u32 {
        let marks = self.beside.iter().flat_map(|mark| mark.slots);
        let slots = self.body.iter().chain([&self.head]).flatten().chain(marks);
        let named = slots.filter_map(|slot| match slot {
            Slot::Variable(variable) => Some(variable + 1),
            Slot::Iri(_) => None,
        });
        named.max().unwrap_or(0)
    }
}

const fn clause(rule: Rule, body: &'static [Pattern], head: Pattern) -> Clause {
    Clause {
        rule,
        body,
        beside: &[],
        head,
        node: None,
    }
}

/// A clause with no premise that creates a node of a class.
const fn member(rule: Rule, class: &'static str, node: Mark) -> Clause {
    Clause {
        rule,
        body: &[],
        beside: &[],
        head: [A, IS_A, is(class)],
        node: Some(node),
    }
}

const fn mark(relation: Relation, slots: &'static [Slot]) -> Mark {
    Mark { relation, slots }
}

const fn is(name: &'static str) -> Slot {
    Slot::Iri(name)
}

const A: Slot = Slot::Variable(0);
const B: Slot = Slot::Variable(1);
const C: Slot = Slot::Variable(2);
const D: Slot = Slot::Variable(3);
const IS_A: Slot = is(TYPE);
/// Any triple.
const ANY: Pattern = [A, B, C];

// The tables from here to `RDFS_MEMBER_AXIOMS` state the entailment patterns
// and the axiomatic triples of a W3C document, and this notice covers them
// alone:
//
// This software includes material copied from or derived from RDF 1.2
// Semantics, https://www.w3.org/TR/2026/CRD-rdf12-semantics-20261217/.
// Copyright © 2004-2026 World Wide Web Consortium.
// https://www.w3.org/copyright/software-license-2023/
//
// The package ships the text of that license as `LICENSE-W3C`.

/// Each triple with a term as its object also holds with the node of the
/// term in its place.
const fn replace(rule: Rule, node: &'static [Mark; 1]) -> Clause {
    Clause {
        rule,
        body: &[ANY],
        beside: node,
        head: [A, B, D],
        node: None,
    }
}

/// The parts of each triple term of the graph.
const PARTS: &[Mark] = &[mark(Relation::TripleTermParts, &[A, B, C, D])];

/// A clause that types a term of each triple term of the graph. The triple
/// term states no triple, so no other premise reads what it is made of.
const fn within(rule: Rule, term: Slot, class: &'static str) -> Clause {
    Clause {
        rule,
        body: &[],
        beside: PARTS,
        head: [term, IS_A, is(class)],
        node: None,
    }
}

const RDF_RULES: [Clause; 7] = [
    Clause {
        rule: Rule::RdfD1,
        body: &[],
        beside: &[mark(Relation::Literal, &[A, B])],
        head: [C, IS_A, B],
        node: Some(mark(Relation::LiteralNode, &[A, C])),
    },
    replace(Rule::RdfD1, &[mark(Relation::LiteralNode, &[C, D])]),
    clause(Rule::RdfD2, &[ANY], [B, IS_A, is(PROPERTY)]),
    within(Rule::RdfD2, C, PROPERTY),
    member(
        Rule::RdfD1a,
        LANG_STRING,
        mark(Relation::DatatypeNode, &[is(LANG_STRING), A]),
    ),
    member(
        Rule::RdfD1a,
        DIR_LANG_STRING,
        mark(Relation::DatatypeNode, &[is(DIR_LANG_STRING), A]),
    ),
    member(
        Rule::RdfD1a,
        STRING,
        mark(Relation::DatatypeNode, &[is(STRING), A]),
    ),
];

const SIX: [Clause; 6] = [
    clause(Rule::Rdfs2, &[[A, is(DOMAIN), B], [C, A, D]], [C, IS_A, B]),
    clause(Rule::Rdfs3, &[[A, is(RANGE), B], [C, A, D]], [D, IS_A, B]),
    clause(
        Rule::Rdfs5,
        &[[A, is(SUB_PROPERTY), B], [B, is(SUB_PROPERTY), C]],
        [A, is(SUB_PROPERTY), C],
    ),
    clause(
        Rule::Rdfs7,
        &[[A, is(SUB_PROPERTY), B], [C, A, D]],
        [C, B, D],
    ),
    clause(
        Rule::Rdfs9,
        &[[A, is(SUB_CLASS), B], [C, IS_A, A]],
        [C, IS_A, B],
    ),
    clause(
        Rule::Rdfs11,
        &[[A, is(SUB_CLASS), B], [B, is(SUB_CLASS), C]],
        [A, is(SUB_CLASS), C],
    ),
];

const RDFS_RULES: [Clause; 17] = [
    Clause {
        rule: Rule::Rdfs14,
        body: &[],
        beside: &[mark(Relation::TripleTerm, &[A])],
        head: [B, IS_A, is(PROPOSITION)],
        node: Some(mark(Relation::TripleTermNode, &[A, B])),
    },
    replace(Rule::Rdfs14, &[mark(Relation::TripleTermNode, &[C, D])]),
    clause(Rule::Rdfs1, &[], [is(LANG_STRING), IS_A, is(DATATYPE)]),
    clause(Rule::Rdfs1, &[], [is(DIR_LANG_STRING), IS_A, is(DATATYPE)]),
    clause(Rule::Rdfs1, &[], [is(STRING), IS_A, is(DATATYPE)]),
    clause(Rule::Rdfs4, &[ANY], [A, IS_A, is(RESOURCE)]),
    clause(Rule::Rdfs4, &[ANY], [B, IS_A, is(RESOURCE)]),
    clause(Rule::Rdfs4, &[ANY], [C, IS_A, is(RESOURCE)]),
    within(Rule::Rdfs4, B, RESOURCE),
    within(Rule::Rdfs4, C, RESOURCE),
    within(Rule::Rdfs4, D, RESOURCE),
    clause(
        Rule::Rdfs6,
        &[[A, IS_A, is(PROPERTY)]],
        [A, is(SUB_PROPERTY), A],
    ),
    clause(
        Rule::Rdfs8,
        &[[A, IS_A, is(CLASS)]],
        [A, is(SUB_CLASS), is(RESOURCE)],
    ),
    clause(Rule::Rdfs10, &[[A, IS_A, is(CLASS)]], [A, is(SUB_CLASS), A]),
    clause(
        Rule::Rdfs12,
        &[[A, IS_A, is(MEMBERSHIP)]],
        [A, is(SUB_PROPERTY), is(MEMBER)],
    ),
    clause(
        Rule::Rdfs13,
        &[[A, IS_A, is(DATATYPE)]],
        [A, is(SUB_CLASS), is(LITERAL)],
    ),
    member(
        Rule::Rdfs14a,
        PROPOSITION,
        mark(Relation::PropositionNode, &[A]),
    ),
];

/// How a rule puts its node in place of a term inside a triple term.
///
/// A program states these clauses for each depth that the triple terms of its
/// graph nest to, from depth zero. One clause builds the triple term with the
/// node at that depth: at depth zero from the node, and at each other depth
/// from what the clause of the depth before built for the object. A second
/// clause lists it as an image of the triple term it is made from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rebuild {
    /// The rule that creates the node.
    pub(crate) rule: Rule,
    /// The relation of a term and its node.
    pub(crate) node: Relation,
    /// The relation of a triple term and its images.
    pub(crate) image: Relation,
    /// The number of triple terms that a term with such a node holds at least.
    /// A term that holds one lies one depth less deep in a graph.
    pub(crate) holds: usize,
}

impl Rebuild {
    /// The number of depths at which a graph can hold the replaced term, for
    /// one whose triple terms nest to a number of levels.
    pub(crate) const fn depths(&self, levels: usize) -> usize {
        levels.saturating_sub(self.holds)
    }
}

const REBUILDS: [Rebuild; 2] = [
    Rebuild {
        rule: Rule::RdfD1,
        node: Relation::LiteralNode,
        image: Relation::LiteralImage,
        holds: 0,
    },
    Rebuild {
        rule: Rule::Rdfs14,
        node: Relation::TripleTermNode,
        image: Relation::TripleTermImage,
        holds: 1,
    },
];

/// The clauses that put a triple term with a node inside it in place of the
/// triple term it is made from.
const REPLACED: [Clause; 2] = [
    replace(REBUILDS[0].rule, &[mark(REBUILDS[0].image, &[C, D])]),
    replace(REBUILDS[1].rule, &[mark(REBUILDS[1].image, &[C, D])]),
];

/// An axiomatic triple.
type Axiom = [&'static str; 3];

const RDF_AXIOMS: [Axiom; 9] = [
    [TYPE, TYPE, PROPERTY],
    [SUBJECT, TYPE, PROPERTY],
    [PREDICATE, TYPE, PROPERTY],
    [OBJECT, TYPE, PROPERTY],
    [REIFIES, TYPE, PROPERTY],
    [FIRST, TYPE, PROPERTY],
    [REST, TYPE, PROPERTY],
    [VALUE, TYPE, PROPERTY],
    [rdf!("nil"), TYPE, LIST],
];

const RDFS_AXIOMS: [Axiom; 41] = [
    [TYPE, DOMAIN, RESOURCE],
    [REIFIES, DOMAIN, RESOURCE],
    [DOMAIN, DOMAIN, PROPERTY],
    [RANGE, DOMAIN, PROPERTY],
    [SUB_PROPERTY, DOMAIN, PROPERTY],
    [SUB_CLASS, DOMAIN, CLASS],
    [SUBJECT, DOMAIN, STATEMENT],
    [PREDICATE, DOMAIN, STATEMENT],
    [OBJECT, DOMAIN, STATEMENT],
    [MEMBER, DOMAIN, RESOURCE],
    [FIRST, DOMAIN, LIST],
    [REST, DOMAIN, LIST],
    [SEE_ALSO, DOMAIN, RESOURCE],
    [DEFINED_BY, DOMAIN, RESOURCE],
    [COMMENT, DOMAIN, RESOURCE],
    [LABEL, DOMAIN, RESOURCE],
    [VALUE, DOMAIN, RESOURCE],
    [TYPE, RANGE, CLASS],
    [REIFIES, RANGE, PROPOSITION],
    [DOMAIN, RANGE, CLASS],
    [RANGE, RANGE, CLASS],
    [SUB_PROPERTY, RANGE, PROPERTY],
    [SUB_CLASS, RANGE, CLASS],
    [SUBJECT, RANGE, RESOURCE],
    [PREDICATE, RANGE, RESOURCE],
    [OBJECT, RANGE, RESOURCE],
    [MEMBER, RANGE, RESOURCE],
    [FIRST, RANGE, RESOURCE],
    [REST, RANGE, LIST],
    [SEE_ALSO, RANGE, RESOURCE],
    [DEFINED_BY, RANGE, RESOURCE],
    [COMMENT, RANGE, LITERAL],
    [LABEL, RANGE, LITERAL],
    [VALUE, RANGE, RESOURCE],
    [rdf!("Alt"), SUB_CLASS, CONTAINER],
    [rdf!("Bag"), SUB_CLASS, CONTAINER],
    [rdf!("Seq"), SUB_CLASS, CONTAINER],
    [MEMBERSHIP, SUB_CLASS, PROPERTY],
    [PROPOSITION, SUB_CLASS, RESOURCE],
    [DEFINED_BY, SUB_PROPERTY, SEE_ALSO],
    [DATATYPE, SUB_CLASS, CLASS],
];

/// The predicate and the object of each axiom of an `rdf:_n` that RDF
/// states.
const RDF_MEMBER_AXIOMS: [[&str; 2]; 1] = [[TYPE, PROPERTY]];

/// The predicate and the object of each axiom of an `rdf:_n` that RDFS
/// adds.
const RDFS_MEMBER_AXIOMS: [[&str; 2]; 3] =
    [[TYPE, MEMBERSHIP], [DOMAIN, RESOURCE], [RANGE, RESOURCE]];

// The D tables use OWL 2 Profiles, section 4.3, Table 8.
// https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/
// Copyright © 2012 W3C® (MIT, ERCIM, Keio), All Rights Reserved.
// https://www.w3.org/copyright/software-license-2023/
//
// D has no way to type a literal outside its memberships or equate
// literals of distinct values. RDF admits neither as an assertion,
// because a literal cannot be a subject. The guards of `dt-not-type`
// and the demand-restricted `dt-diff` are therefore empty in D.
const DT_TYPES: [Clause; Datatype::ALL.len()] = {
    let mut types = [clause(Rule::DtType1, &[], [IS_A, IS_A, is(DATATYPE)]); Datatype::ALL.len()];
    let mut i = 0;
    while i < types.len() {
        types[i].head[0] = is(Datatype::ALL[i].iri());
        i += 1;
    }
    types
};

const DT_VALUES: [Clause; 2] = [
    Clause {
        beside: &[
            mark(Relation::Kind, &[A, C]),
            mark(Relation::KindMember, &[C, B]),
        ],
        ..clause(Rule::DtType2, &[], [A, IS_A, B])
    },
    Clause {
        beside: &[mark(Relation::Representative, &[A, B])],
        ..clause(
            Rule::DtEq,
            &[],
            [A, is("http://www.w3.org/2002/07/owl#sameAs"), B],
        )
    },
];

/// An entailment regime with the rules that run under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Profile {
    /// Simple entailment. It has no rule and no axiom, so the closure of a
    /// graph is the graph.
    Simple,
    /// RDF entailment: its axioms, `rdfD1`, `rdfD1a` and `rdfD2`.
    Rdf,
    /// RDFS entailment: the axioms of RDF and RDFS, `rdfD1`, `rdfD1a`,
    /// `rdfD2` and `rdfs1` to `rdfs14a`.
    Rdfs,
    /// Exactly the rules `rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`, `rdfs9` and
    /// `rdfs11` of RDFS, with no axiom.
    RdfsSix,
    /// Table 8 of OWL 2 Profiles on literal objects of the graph.
    D,
    /// OWL 2 RL/RDF with the three RDFS extensions and all RDF output.
    OwlRl,
    /// Omit new reflexive equalities and new triples solely in the RDF,
    /// RDFS, OWL and XML Schema namespaces. Keep explicit graph triples.
    OwlRlDomain,
}

impl Profile {
    /// Every profile.
    pub const ALL: [Self; 7] = [
        Self::Simple,
        Self::Rdf,
        Self::Rdfs,
        Self::RdfsSix,
        Self::D,
        Self::OwlRl,
        Self::OwlRlDomain,
    ];

    /// The name of the profile.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Rdf => "rdf",
            Self::Rdfs => "rdfs",
            Self::RdfsSix => "rdfs-six",
            Self::D => "d",
            Self::OwlRl => "owl-rl",
            Self::OwlRlDomain => "owl-rl-domain",
        }
    }

    /// The fragment a complete closure of the profile covers.
    ///
    /// It names each part of the regime that the closure leaves out: the
    /// rules that do not run, the axioms of an `rdf:_n` the graph does not
    /// name and the consistency of the graph. An inconsistent graph entails
    /// every triple, and its closure is still that of the rules.
    #[must_use]
    pub const fn fragment(self) -> &'static str {
        match self {
            Self::Simple => "simple entailment",
            Self::OwlRl | Self::OwlRlDomain => {
                "OWL 2 Profiles section 4.3 with rdfs6, rdfs8 and rdfs10, nonempty finite RDF lists, opaque triple terms, admitted literal objects and differences only between equated values"
            }
            Self::D => {
                "OWL 2 Profiles Table 8 over admitted literal objects, with one equality representative per value and differences only between equated terms"
            }
            Self::Rdf => {
                "RDF entailment with one node for each literal of a recognized datatype of the graph, with the axioms of each rdf:_n of the graph and of no other and with no check that the graph is consistent"
            }
            Self::Rdfs => {
                "RDFS entailment with one node for each literal of a recognized datatype and each triple term of the graph, with the axioms of each rdf:_n of the graph and of no other and with no check that the graph is consistent"
            }
            Self::RdfsSix => "the rules rdfs2, rdfs3, rdfs5, rdfs7, rdfs9 and rdfs11",
        }
    }

    /// The rules that run, in the order of [`Rule`].
    #[must_use]
    pub const fn rules(self) -> &'static [Rule] {
        match self {
            Self::Simple => &[],
            Self::OwlRl | Self::OwlRlDomain => rl::RULES,
            Self::D => &[
                Rule::DtType1,
                Rule::DtType2,
                Rule::DtEq,
                Rule::DtDiff,
                Rule::DtNotType,
            ],
            Self::Rdf => &[Rule::RdfD1, Rule::RdfD1a, Rule::RdfD2],
            Self::Rdfs => &[
                Rule::RdfD1,
                Rule::RdfD1a,
                Rule::RdfD2,
                Rule::Rdfs1,
                Rule::Rdfs2,
                Rule::Rdfs3,
                Rule::Rdfs4,
                Rule::Rdfs5,
                Rule::Rdfs6,
                Rule::Rdfs7,
                Rule::Rdfs8,
                Rule::Rdfs9,
                Rule::Rdfs10,
                Rule::Rdfs11,
                Rule::Rdfs12,
                Rule::Rdfs13,
                Rule::Rdfs14,
                Rule::Rdfs14a,
            ],
            Self::RdfsSix => &[
                Rule::Rdfs2,
                Rule::Rdfs3,
                Rule::Rdfs5,
                Rule::Rdfs7,
                Rule::Rdfs9,
                Rule::Rdfs11,
            ],
        }
    }

    /// The finite datatype map for value reasoning, empty outside D and OWL RL.
    #[must_use]
    pub const fn datatype_map(self) -> &'static [Datatype] {
        match self {
            Self::D | Self::OwlRl | Self::OwlRlDomain => &Datatype::ALL,
            Self::Simple | Self::Rdf | Self::Rdfs | Self::RdfsSix => &[],
        }
    }

    /// The rules of the regime that do not run, in the order of [`Rule`].
    #[must_use]
    pub const fn unrun(self) -> &'static [Rule] {
        match self {
            Self::Simple | Self::Rdf | Self::Rdfs | Self::D | Self::OwlRl | Self::OwlRlDomain => {
                &[]
            }
            Self::RdfsSix => &[
                Rule::RdfD1,
                Rule::RdfD1a,
                Rule::RdfD2,
                Rule::Rdfs1,
                Rule::Rdfs4,
                Rule::Rdfs6,
                Rule::Rdfs8,
                Rule::Rdfs10,
                Rule::Rdfs12,
                Rule::Rdfs13,
                Rule::Rdfs14,
                Rule::Rdfs14a,
            ],
        }
    }

    /// The identity of the rule contract: the specification, every clause
    /// and axiom of the profile, the axioms of an `rdf:_n` and the rules
    /// that do not run.
    ///
    /// It does not depend on a graph. Two versions of this package give one
    /// identity to a profile exactly when these are equal. The report of a
    /// stop names it, so it requests no memory.
    #[must_use]
    pub fn identity(self) -> Digest {
        let mut key = KeyWriter::digesting(Domain::Regime, VERSION);
        if self.datatype_map().is_empty() {
            key.text(SPECIFICATION).text(self.id());
        } else {
            key.text(PROFILES)
                .text(self.id())
                .text(SYNTAX)
                .text(self.fragment());
            for rule in self.rules() {
                key.text(rule.id());
            }
            for datatype in self.datatype_map() {
                key.text(datatype.iri()).text(datatype.restriction());
            }
        }
        key.uint(self.clauses().count() as u64);
        for clause in self.clauses() {
            key.text(clause.rule.id()).uint(clause.body.len() as u64);
            for slot in clause.body.iter().chain([&clause.head]).flatten() {
                slot.write(&mut key);
            }
        }
        key.uint(self.axioms().count() as u64);
        for name in self.axioms().flatten() {
            key.text(name);
        }
        key.uint(self.member_axioms().count() as u64);
        for name in self.member_axioms().flatten() {
            key.text(name);
        }
        key.uint(self.unrun().len() as u64);
        for rule in self.unrun() {
            key.text(rule.id());
        }
        // The final fields identify the relations beside the triples.
        for (position, clause) in (0_u64..).zip(self.clauses()) {
            let beside = clause.beside.iter().map(|mark| (0, mark));
            for (part, mark) in beside.chain(clause.node.iter().map(|mark| (1, mark))) {
                key.uint(position).uint(part).text(mark.relation.name());
                mark.slots.iter().for_each(|slot| slot.write(&mut key));
            }
        }
        // The clauses that a graph adds follow from these fields.
        for rebuild in self.rebuilds() {
            key.text(rebuild.rule.id())
                .text(rebuild.node.name())
                .text(rebuild.image.name())
                .uint(rebuild.holds as u64);
        }
        if self.is_rl() {
            rl::identify(&mut key);
        }
        key.sum()
    }

    pub(crate) const fn is_rl(self) -> bool {
        matches!(self, Self::OwlRl | Self::OwlRlDomain)
    }

    pub(crate) fn laws(self) -> &'static [rl::Law] {
        if self.is_rl() { rl::LAWS } else { &[] }
    }

    /// Whether some rule of the profile creates a node. The closure of such
    /// a profile is that of a chase.
    #[must_use]
    pub fn creates_nodes(self) -> bool {
        self.clauses().any(|clause| clause.node.is_some())
    }

    /// Whether some rule of the profile reads a relation.
    pub(crate) fn reads(self, relation: Relation) -> bool {
        let mut read = self.clauses().flat_map(|clause| clause.beside);
        read.any(|mark| mark.relation == relation)
    }

    /// The clauses of the rules that run. RDFS entailment includes the
    /// patterns of RDF entailment.
    pub(crate) fn clauses(self) -> impl Iterator<Item = &'static Clause> {
        let parts: [&[Clause]; 4] = match self {
            Self::Simple => [&[], &[], &[], &[]],
            Self::D => [&DT_TYPES, &DT_VALUES, &[], &[]],
            // The clauses of `rdfs6`, `rdfs8` and `rdfs10`.
            Self::OwlRl | Self::OwlRlDomain => [&DT_TYPES, &DT_VALUES, &RDFS_RULES[11..14], &[]],
            Self::Rdf => [&RDF_RULES, &[], &[], REPLACED.get(..1).unwrap_or_default()],
            Self::Rdfs => [&RDF_RULES, &SIX, &RDFS_RULES, &REPLACED],
            Self::RdfsSix => [&SIX, &[], &[], &[]],
        };
        parts.into_iter().flatten()
    }

    /// How the rules that run put their nodes inside a triple term.
    pub(crate) const fn rebuilds(self) -> &'static [Rebuild] {
        match self {
            Self::Simple | Self::D | Self::RdfsSix | Self::OwlRl | Self::OwlRlDomain => &[],
            Self::Rdf => REBUILDS.split_at(1).0,
            Self::Rdfs => &REBUILDS,
        }
    }

    /// The rules of the clauses that a program over a graph states, in order,
    /// for a graph whose triple terms nest to a number of levels.
    pub(crate) fn stated(self, levels: usize) -> impl Iterator<Item = Rule> {
        let fixed = self.clauses().map(|clause| clause.rule);
        let built = self.rebuilds().iter().flat_map(move |rebuild| {
            let clauses = rebuild.depths(levels).saturating_mul(2);
            core::iter::repeat_n(rebuild.rule, clauses)
        });
        fixed.chain(built)
    }

    /// The axioms that do not depend on the graph.
    pub(crate) fn axioms(self) -> impl Iterator<Item = &'static Axiom> {
        let parts: [&[Axiom]; 2] = match self {
            Self::Simple | Self::RdfsSix | Self::D | Self::OwlRl | Self::OwlRlDomain => [&[], &[]],
            Self::Rdf => [&RDF_AXIOMS, &[]],
            Self::Rdfs => [&RDF_AXIOMS, &RDFS_AXIOMS],
        };
        parts.into_iter().flatten()
    }

    /// The predicate and the object of each axiom of an `rdf:_n`.
    pub(crate) fn member_axioms(self) -> impl Iterator<Item = &'static [&'static str; 2]> {
        let parts: [&[[&str; 2]]; 2] = match self {
            Self::Simple | Self::RdfsSix | Self::D | Self::OwlRl | Self::OwlRlDomain => [&[], &[]],
            Self::Rdf => [&RDF_MEMBER_AXIOMS, &[]],
            Self::Rdfs => [&RDF_MEMBER_AXIOMS, &RDFS_MEMBER_AXIOMS],
        };
        parts.into_iter().flatten()
    }
}

/// Whether a datatype is recognized. The value of a literal of any other
/// datatype is unknown, and no rule types it.
pub(crate) fn is_recognized(datatype: &str) -> bool {
    [LANG_STRING, DIR_LANG_STRING, STRING].contains(&datatype)
}

/// Whether an identifier is an `rdf:_n`: a decimal number from one up with
/// no leading zero after the underscore.
pub(crate) fn is_member(name: &str) -> bool {
    let number = name.strip_prefix(MEMBER_PREFIX);
    number.is_some_and(|number| {
        let digits = number.bytes().all(|byte| byte.is_ascii_digit());
        digits && !number.is_empty() && !number.starts_with('0')
    })
}
