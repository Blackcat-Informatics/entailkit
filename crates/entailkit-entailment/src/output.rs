// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The triples of an output, which own the labels of their blank nodes.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::sync::Arc;
use alloc::vec::Vec;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of, grow};
use entailkit_evidence::{Meter, Stop};
use entailkit_rdf::{Term, Triple};

/// What the label of a new blank node starts with. The rest is the identity
/// of the node, and a number when the graph holds that label.
const PREFIX: &str = "ek";

/// Whether a label of the graph could be that of a new blank node.
pub(crate) fn is_reserved(label: &str) -> bool {
    label.starts_with(PREFIX)
}

/// The label of a new blank node. It is a function of the identity of the
/// node, which is the digest of its rule, its variable and the terms it was
/// created for, and of the labels of the graph.
///
/// Two identities have labels that differ in the part of fixed length, with
/// a number or without. The search ends, because the graph holds a finite
/// number of labels. The label is held as a name before it is kept.
pub(crate) fn label(
    identity: &Digest,
    taken: &BTreeSet<&str>,
    meter: &mut dyn Meter,
) -> Result<Arc<str>, Stop> {
    // The digest is 64 letters, and a number is at most 20 digits.
    let most = (PREFIX.len() + 64 + 1 + 20) as u64;
    let mut scratch = Scratch::default();
    scratch.hold(most.saturating_mul(5), meter)?;
    let base = format!("{PREFIX}{identity}");
    let mut label = base.clone();
    let mut number = 0_u64;
    while taken.contains(label.as_str()) {
        number = number.saturating_add(1);
        label = format!("{base}-{number}");
    }
    meter.hold(Quantity::TermBytes, label.len() as u64)?;
    meter.hold(Quantity::Memory, shared(&label))?;
    let label = label.into();
    scratch.end(meter);
    Ok(label)
}

/// The bytes that a shared label requests: its text, and two counts beside
/// it.
pub(crate) const fn shared(label: &str) -> u64 {
    bytes_of::<[usize; 2]>(1)
        .saturating_add(label.len() as u64)
        .next_multiple_of(align_of::<usize>() as u64)
}

/// A term of an output triple.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Node<'a> {
    /// A term of the graph or of the rules that is no blank node.
    Given(Term<'a>),
    /// A blank node with its label.
    Blank(Arc<str>),
    /// A triple term of the graph with a created node in place of the object
    /// at a depth, as [`Built`](entailkit_rdf::Built) states it.
    #[cfg(feature = "construction-exercise")]
    Built(&'a Triple<'a>, usize, Arc<str>),
}

impl<'a> Node<'a> {
    /// Takes a term with a label of its own.
    pub(crate) fn new(term: Term<'a>) -> Self {
        match term {
            Term::Blank(label) => Self::Blank(label.into()),
            _ => Self::Given(term),
        }
    }

    fn term(&self) -> Term<'_> {
        match self {
            Self::Given(term) => *term,
            Self::Blank(label) => Term::Blank(label),
            #[cfg(feature = "construction-exercise")]
            Self::Built(within, depth, node) => Term::Built(entailkit_rdf::Built {
                within,
                depth: *depth,
                node,
            }),
        }
    }
}

/// The triples of an output, each once.
///
/// The value owns the label of each blank node that is a subject or an
/// object, and of each new one inside a triple term. The other text is that
/// of the graph, the labels it has inside a triple term included. A triple that it yields borrows from the value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Triples<'a>(Vec<(Node<'a>, &'a str, Node<'a>)>);

impl<'a> Triples<'a> {
    /// The number of triples.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there is no triple.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The triples in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Triple<'_>> {
        self.0.iter().map(|(subject, predicate, object)| Triple {
            subject: subject.term(),
            predicate,
            object: object.term(),
        })
    }

    pub(crate) fn push(
        &mut self,
        subject: Node<'a>,
        predicate: &'a str,
        object: Node<'a>,
        meter: &mut dyn Meter,
    ) -> Result<(), Stop> {
        grow(&mut self.0, 1, meter)?;
        self.0.push((subject, predicate, object));
        Ok(())
    }
}
