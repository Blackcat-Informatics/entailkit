// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The rules of the RIF regime, which a caller states as typed input.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::fmt;

use entailkit_core::{Diagnostic, Digest, Domain, KeySink, KeyWriter, Kind, SourcePath};
use entailkit_rdf::{Direction, Term};
use thin_rust_error::StructuredError;

/// The edition of RIF Core that the rules follow.
const CORE: &str = "https://www.w3.org/TR/2013/REC-rif-core-20130205/";
/// The edition of the reading of a triple as a frame.
const COMBINATION: &str = "https://www.w3.org/TR/2013/REC-rif-rdf-owl-20130205/";
/// The layout version of the key of a rule set.
const VERSION: u8 = 1;

/// One place of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RifTerm<'a> {
    /// A variable by its name, which is scoped to its rule.
    Variable(&'a str),
    /// A constant: an identifier or a literal.
    Constant(Term<'a>),
}

/// A frame `object[attribute -> value]`, which holds exactly when the
/// triple of its three terms does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame<'a> {
    /// The object, which is the subject of the triple.
    pub object: RifTerm<'a>,
    /// The attribute, which is the predicate of the triple.
    pub attribute: RifTerm<'a>,
    /// The value, which is the object of the triple.
    pub value: RifTerm<'a>,
}

impl<'a> Frame<'a> {
    /// The places with their names in a source path.
    const fn places(&self) -> [(&'static str, RifTerm<'a>); 3] {
        [
            ("object", self.object),
            ("attribute", self.attribute),
            ("value", self.value),
        ]
    }

    pub(crate) fn terms(&self) -> [RifTerm<'a>; 3] {
        self.places().map(|(_, term)| term)
    }
}

/// A definite rule: for all values of its variables, every frame of the
/// head holds when every frame of the body does.
///
/// A rule with an empty body states its head as facts. A rule with an empty
/// head concludes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RifRule<'a> {
    /// The condition, as a conjunction.
    pub body: &'a [Frame<'a>],
    /// The conclusion, as a conjunction.
    pub head: &'a [Frame<'a>],
}

/// Why a rule is outside the rules that the regime takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RifFault {
    /// A constant is a blank node. RIF has none, and a label in a rule is
    /// not that of the graph.
    Blank,
    /// A constant is a triple term, which RIF Core cannot state.
    TripleTerm,
    /// A variable of the head occurs in no frame of the body.
    Unsafe {
        /// The name of the variable.
        variable: Box<str>,
    },
}

impl fmt::Display for RifFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank => formatter.write_str("a blank node is no constant of a rule"),
            Self::TripleTerm => formatter.write_str("a triple term is no constant of a rule"),
            Self::Unsafe { variable } => {
                write!(formatter, "the body does not bind the variable {variable}")
            }
        }
    }
}

impl core::error::Error for RifFault {}

impl StructuredError for RifFault {
    thin_rust_error::error_visit! {
        Blank => "rif-fault-blank" {},
        TripleTerm => "rif-fault-triple-term" {},
        Unsafe { variable } => "rif-fault-unsafe" { "variable" => Identifier(variable) },
    }
}

/// Rules that the RIF regime takes, with their identity.
///
/// Every constant is an identifier or a literal, and the body of a rule
/// binds each variable of its head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RifRules<'a> {
    rules: &'a [RifRule<'a>],
    identity: Digest,
}

impl<'a> RifRules<'a> {
    /// The fragment that a complete closure under some rules covers.
    pub const FRAGMENT: &'static str = "definite rules of RIF Core over frames, combined with an RDF graph under simple entailment, with constants compared as RDF terms and not by value, and with no positional atom, no list, no built-in, no membership, no equality, no disjunction and no existential condition";

    /// Checks some rules.
    ///
    /// The check runs outside every ceiling and cancellation of a run. Its
    /// time is linear in the text of the rules, up to a logarithm of the
    /// number of variables of a rule, and it holds a diagnostic for each
    /// fault. A host that takes rules from elsewhere bounds their size first.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic for each place of a frame that is at fault. Its
    /// path is `rules[i].body[j]` or `rules[i].head[j]` with the field
    /// `object`, `attribute` or `value`.
    pub fn new(rules: &'a [RifRule<'a>]) -> Result<Self, Vec<Diagnostic<RifFault>>> {
        let mut faults = Vec::new();
        for (index, rule) in (0..).zip(rules) {
            let mut bound = BTreeSet::new();
            for (part, frames) in [("body", rule.body), ("head", rule.head)] {
                for (at, frame) in (0..).zip(frames) {
                    for (place, term) in frame.places() {
                        let fault = match term {
                            RifTerm::Constant(Term::Blank(_)) => RifFault::Blank,
                            RifTerm::Constant(Term::Triple(_) | Term::Built(_)) => {
                                RifFault::TripleTerm
                            }
                            RifTerm::Variable(name) if part == "body" => {
                                bound.insert(name);
                                continue;
                            }
                            RifTerm::Variable(name) if !bound.contains(name) => RifFault::Unsafe {
                                variable: name.into(),
                            },
                            _ => continue,
                        };
                        let path = SourcePath::root().field("rules").index(index);
                        let path = path.field(part).index(at).field(place);
                        faults.push(Diagnostic::new(Kind::InvalidInput, path, fault));
                    }
                }
            }
        }
        if faults.is_empty() {
            let identity = identity(rules);
            Ok(Self { rules, identity })
        } else {
            Err(faults)
        }
    }

    /// The rules, in the order that the counts of a report follow.
    #[must_use]
    pub const fn rules(&self) -> &'a [RifRule<'a>] {
        self.rules
    }

    /// The identity of the rule contract: the specifications, the fragment
    /// and every rule in order.
    ///
    /// It does not depend on a graph, on the names of the variables or on
    /// the ASCII case of a language tag.
    #[must_use]
    pub const fn identity(&self) -> Digest {
        self.identity
    }
}

fn identity(rules: &[RifRule<'_>]) -> Digest {
    let mut key = KeyWriter::digesting(Domain::Regime, VERSION);
    key.text(CORE).text(COMBINATION).text(RifRules::FRAGMENT);
    key.uint(rules.len() as u64);
    for rule in rules {
        // A variable is numbered by its first place in the rule.
        let mut numbers = BTreeMap::new();
        for frames in [rule.body, rule.head] {
            key.uint(frames.len() as u64);
            for term in frames.iter().flat_map(Frame::terms) {
                match term {
                    RifTerm::Variable(name) => {
                        let next = numbers.len() as u64;
                        key.uint(0).uint(*numbers.entry(name).or_insert(next));
                    }
                    RifTerm::Constant(term) => constant(term, &mut key),
                }
            }
        }
    }
    key.sum()
}

/// Writes a constant of an admitted rule.
fn constant<S: KeySink>(term: Term<'_>, key: &mut KeyWriter<S>) {
    match term {
        Term::Iri(iri) => {
            key.uint(1).text(iri);
        }
        Term::Literal(literal) => {
            key.uint(2).text(literal.lexical).text(literal.datatype);
            match literal.language {
                Some(tag) => key.uint(1).text(&tag.to_ascii_lowercase()),
                None => key.uint(0),
            };
            key.uint(match literal.direction {
                None => 0,
                Some(Direction::LeftToRight) => 1,
                Some(Direction::RightToLeft) => 2,
            });
        }
        // An admitted rule holds neither.
        Term::Blank(_) | Term::Triple(_) | Term::Built(_) => {}
    }
}
