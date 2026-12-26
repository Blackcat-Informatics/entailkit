// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The rules and the axioms of each profile, as data.

use core::fmt;

use entailkit_core::{Digest, Domain, KeyWriter};

/// The specification whose rule patterns and axiomatic triples the tables
/// state.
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

/// A rule pattern of RDF 1.2 Semantics.
///
/// `rdfs4` types the subject, the predicate and the object of a triple, and
/// `rdfs1` types each recognized datatype. Each is one rule under one name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// `rdfD1`: a literal has a node of its datatype. It is not run.
    RdfD1,
    /// `rdfD1a`: a datatype has a node of it. It is not run.
    RdfD1a,
    /// `rdfD2`: a predicate is a property.
    RdfD2,
    /// `rdfs1`: a recognized datatype is a datatype.
    Rdfs1,
    /// `rdfs2`: a subject is of the domain of its predicate.
    Rdfs2,
    /// `rdfs3`: an object is of the range of its predicate.
    Rdfs3,
    /// `rdfs4`: each term of a triple is a resource.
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
    /// `rdfs14`: a triple term has a node that is a proposition. It is not
    /// run.
    Rdfs14,
    /// `rdfs14a`: some node is a proposition. It is not run.
    Rdfs14a,
}

impl Rule {
    /// The name of the rule in the specification.
    #[must_use]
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

/// A triple pattern: subject, predicate and object.
pub(crate) type Pattern = [Slot; 3];

/// A Datalog clause. A rule of the specification is one clause or more.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Clause {
    /// The rule the clause states.
    pub(crate) rule: Rule,
    /// The premises. They name the variables of the clause from zero with
    /// no gap.
    pub(crate) body: &'static [Pattern],
    /// The conclusion. It names only variables of the premises.
    pub(crate) head: Pattern,
}

impl Clause {
    /// The number of variables.
    pub(crate) fn width(&self) -> u32 {
        let named = self.body.iter().flatten().filter_map(|slot| match slot {
            Slot::Variable(variable) => Some(variable + 1),
            Slot::Iri(_) => None,
        });
        named.max().unwrap_or(0)
    }
}

const fn clause(rule: Rule, body: &'static [Pattern], head: Pattern) -> Clause {
    Clause { rule, body, head }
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

const RDF_RULES: [Clause; 1] = [clause(Rule::RdfD2, &[ANY], [B, IS_A, is(PROPERTY)])];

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

const RDFS_RULES: [Clause; 12] = [
    clause(
        Rule::Rdfs1,
        &[],
        [is(rdf!("langString")), IS_A, is(DATATYPE)],
    ),
    clause(
        Rule::Rdfs1,
        &[],
        [is(rdf!("dirLangString")), IS_A, is(DATATYPE)],
    ),
    clause(
        Rule::Rdfs1,
        &[],
        [
            is("http://www.w3.org/2001/XMLSchema#string"),
            IS_A,
            is(DATATYPE),
        ],
    ),
    clause(Rule::Rdfs4, &[ANY], [A, IS_A, is(RESOURCE)]),
    clause(Rule::Rdfs4, &[ANY], [B, IS_A, is(RESOURCE)]),
    clause(Rule::Rdfs4, &[ANY], [C, IS_A, is(RESOURCE)]),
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
    // RDFS entailment includes the pattern of RDF entailment.
    RDF_RULES[0],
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

/// An entailment regime with the rules that run under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Profile {
    /// Simple entailment. It has no rule and no axiom, so the closure of a
    /// graph is the graph.
    Simple,
    /// RDF entailment: its axioms and `rdfD2`.
    Rdf,
    /// RDFS entailment: the axioms of RDF and RDFS, `rdfD2` and `rdfs1` to
    /// `rdfs13`.
    Rdfs,
    /// Exactly the rules `rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`, `rdfs9` and
    /// `rdfs11` of RDFS, with no axiom.
    RdfsSix,
}

impl Profile {
    /// Every profile.
    pub const ALL: [Self; 4] = [Self::Simple, Self::Rdf, Self::Rdfs, Self::RdfsSix];

    /// The name of the profile.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Rdf => "rdf",
            Self::Rdfs => "rdfs",
            Self::RdfsSix => "rdfs-six",
        }
    }

    /// The fragment a complete closure of the profile covers.
    ///
    /// It names each part of the regime that the closure leaves out: the
    /// rules that do not run, the axioms of an `rdf:_n` the graph does not
    /// name, what follows about the terms inside a triple term, and the
    /// consistency of the graph. An inconsistent graph entails every triple,
    /// and its closure is still that of the rules.
    #[must_use]
    pub const fn fragment(self) -> &'static str {
        match self {
            Self::Simple => "simple entailment",
            Self::Rdf => {
                "RDF entailment without rdfD1 and rdfD1a, with the axioms of each rdf:_n of the graph and of no other, with no rule applied inside a triple term and with no check that the graph is consistent"
            }
            Self::Rdfs => {
                "RDFS entailment without rdfD1, rdfD1a, rdfs14 and rdfs14a, with the axioms of each rdf:_n of the graph and of no other, with no rule applied inside a triple term and with no check that the graph is consistent"
            }
            Self::RdfsSix => "the rules rdfs2, rdfs3, rdfs5, rdfs7, rdfs9 and rdfs11",
        }
    }

    /// The rules that run, in the order of [`Rule`].
    #[must_use]
    pub const fn rules(self) -> &'static [Rule] {
        match self {
            Self::Simple => &[],
            Self::Rdf => &[Rule::RdfD2],
            Self::Rdfs => &[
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

    /// The rules of the regime that do not run, in the order of [`Rule`].
    #[must_use]
    pub const fn unrun(self) -> &'static [Rule] {
        match self {
            Self::Simple => &[],
            Self::Rdf => &[Rule::RdfD1, Rule::RdfD1a],
            Self::Rdfs => &[Rule::RdfD1, Rule::RdfD1a, Rule::Rdfs14, Rule::Rdfs14a],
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
    /// identity to a profile exactly when these are equal.
    #[must_use]
    pub fn identity(self) -> Digest {
        let mut key = KeyWriter::new(Domain::Regime, VERSION);
        key.text(SPECIFICATION).text(self.id());
        key.uint(self.clauses().count() as u64);
        for clause in self.clauses() {
            key.text(clause.rule.id()).uint(clause.body.len() as u64);
            for slot in clause.body.iter().chain([&clause.head]).flatten() {
                match slot {
                    Slot::Variable(variable) => key.uint(0).uint(u64::from(*variable)),
                    Slot::Iri(name) => key.uint(1).text(name),
                };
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
        key.finish().digest()
    }

    /// The clauses of the rules that run.
    pub(crate) fn clauses(self) -> impl Iterator<Item = &'static Clause> {
        let parts: [&[Clause]; 2] = match self {
            Self::Simple => [&[], &[]],
            Self::Rdf => [&RDF_RULES, &[]],
            Self::Rdfs => [&SIX, &RDFS_RULES],
            Self::RdfsSix => [&SIX, &[]],
        };
        parts.into_iter().flatten()
    }

    /// The axioms that do not depend on the graph.
    pub(crate) fn axioms(self) -> impl Iterator<Item = &'static Axiom> {
        let parts: [&[Axiom]; 2] = match self {
            Self::Simple | Self::RdfsSix => [&[], &[]],
            Self::Rdf => [&RDF_AXIOMS, &[]],
            Self::Rdfs => [&RDF_AXIOMS, &RDFS_AXIOMS],
        };
        parts.into_iter().flatten()
    }

    /// The predicate and the object of each axiom of an `rdf:_n`.
    pub(crate) fn member_axioms(self) -> impl Iterator<Item = &'static [&'static str; 2]> {
        let parts: [&[[&str; 2]]; 2] = match self {
            Self::Simple | Self::RdfsSix => [&[], &[]],
            Self::Rdf => [&RDF_MEMBER_AXIOMS, &[]],
            Self::Rdfs => [&RDF_MEMBER_AXIOMS, &RDFS_MEMBER_AXIOMS],
        };
        parts.into_iter().flatten()
    }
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
