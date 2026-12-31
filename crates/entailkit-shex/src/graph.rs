// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The terms of a borrowed graph by number, and the triples at each node.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::ops::Range;

use entailkit_core::{ADDRESSABLE, Bound, Quantity, bytes_of, lists_bytes, map_bytes};
use entailkit_evidence::{Meter, Stop};
use entailkit_rdf::{Direction, Term, Triple};

use crate::work::Work;

/// The number of a term.
pub(crate) type NodeId = u32;

/// A language tag, compared without regard to ASCII case.
#[derive(Debug, Clone, Copy)]
struct Tag<'a>(&'a str);

fn folded(tag: &str) -> impl Iterator<Item = u8> + '_ {
    tag.bytes().map(|byte| byte.to_ascii_lowercase())
}

impl Ord for Tag<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        folded(self.0).cmp(folded(other.0))
    }
}

impl PartialOrd for Tag<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Tag<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Tag<'_> {}

/// What identifies a term. A triple term is identified by its parts, so a
/// comparison follows no nesting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Key<'a> {
    Iri(&'a str),
    Blank(&'a str),
    /// The last part is whether the text reads from right to left.
    Literal(&'a str, &'a str, Option<Tag<'a>>, Option<bool>),
    Triple([NodeId; 3]),
}

/// Some terms, each with its parts, by number. The numbers count up from
/// `first`.
#[derive(Debug)]
pub(crate) struct Terms<'a> {
    first: usize,
    list: Vec<Term<'a>>,
    ids: BTreeMap<Key<'a>, NodeId>,
}

impl<'a> Terms<'a> {
    pub(crate) const fn new(first: usize) -> Self {
        Self {
            first,
            list: Vec::new(),
            ids: BTreeMap::new(),
        }
    }

    pub(crate) fn get(&self, id: NodeId) -> Option<Term<'a>> {
        let at = (id as usize).checked_sub(self.first)?;
        self.list.get(at).copied()
    }

    /// Numbers a term by its parts, innermost first, and enters each that
    /// neither `beneath` nor this holds.
    pub(crate) fn enter(
        &mut self,
        term: Term<'a>,
        beneath: Option<&Self>,
        work: &mut Work<'_>,
    ) -> Result<NodeId, Stop> {
        let mark = work.nested();
        let mut pending = Vec::new();
        let mut done: Vec<NodeId> = Vec::new();
        let mut item = Item::Read(term);
        loop {
            work.step()?;
            let (key, term) = match item {
                Item::Read(term) => match read(term) {
                    Read::Key(key) => (key, term),
                    Read::Parts(content) => {
                        work.push_nested(&mut pending, Item::Build(term))?;
                        work.push_nested(&mut pending, Item::Read(content.object))?;
                        work.push_nested(&mut pending, Item::Read(Term::Iri(content.predicate)))?;
                        item = Item::Read(content.subject);
                        continue;
                    }
                },
                Item::Build(term) => {
                    let (object, predicate, subject) = (done.pop(), done.pop(), done.pop());
                    let (Some(object), Some(predicate), Some(subject)) =
                        (object, predicate, subject)
                    else {
                        return Err(wide());
                    };
                    (Key::Triple([subject, predicate, object]), term)
                }
            };
            let id = self.resolve(key, term, beneath, work)?;
            let Some(next) = pending.pop() else {
                work.rewind_nested(mark);
                return Ok(id);
            };
            item = next;
            work.push_nested(&mut done, id)?;
        }
    }

    fn resolve(
        &mut self,
        key: Key<'a>,
        term: Term<'a>,
        beneath: Option<&Self>,
        work: &mut Work<'_>,
    ) -> Result<NodeId, Stop> {
        let below = beneath.and_then(|terms| terms.ids.get(&key));
        if let Some(&id) = below.or_else(|| self.ids.get(&key)) {
            return Ok(id);
        }
        let id = self.first.saturating_add(self.list.len());
        let id = NodeId::try_from(id).map_err(|_width| wide())?;
        work.enter::<(Key<'a>, NodeId)>(self.ids.len())?;
        self.ids.insert(key, id);
        work.push(&mut self.list, term)?;
        Ok(id)
    }
}

/// A graph prepared for validation. It borrows the triples of the caller and
/// no plan holds it. The triples at a node keep the order of the graph, and a
/// triple that the graph repeats counts once, at its first place.
#[derive(Debug)]
pub struct Graph<'a> {
    terms: Terms<'a>,
    /// The end of the triples that leave each node.
    leaving: Vec<usize>,
    /// The predicate and the object of each triple, by subject.
    out: Vec<(NodeId, NodeId)>,
    /// The object, the predicate and the subject of each triple, sorted by
    /// the first two and then in the order of the graph.
    into: Vec<[NodeId; 3]>,
    memory: u64,
}

impl<'a> Graph<'a> {
    /// Reads the triples of a graph.
    ///
    /// The triples include those that link a reifier to its triple term and
    /// those that annotate a reifier. A shape reads them as any other.
    ///
    /// Each term and each triple charges a step. The memory of the graph
    /// stays held in the account, and [`memory`](Self::memory) states it.
    ///
    /// # Errors
    ///
    /// Returns the [`Stop`] of the account, which then holds no memory of the
    /// graph.
    pub fn read(triples: &[Triple<'a>], meter: &mut dyn Meter) -> Result<Self, Stop> {
        let mut work = Work::new(meter);
        let mut graph = Self {
            terms: Terms::new(0),
            leaving: Vec::new(),
            out: Vec::new(),
            into: Vec::new(),
            memory: 0,
        };
        let mut seen = BTreeSet::new();
        let mut rows = Vec::new();
        for triple in triples {
            work.step()?;
            let row = [
                graph.terms.enter(triple.subject, None, &mut work)?,
                graph
                    .terms
                    .enter(Term::Iri(triple.predicate), None, &mut work)?,
                graph.terms.enter(triple.object, None, &mut work)?,
            ];
            if !seen.contains(&row) {
                work.enter::<[NodeId; 3]>(seen.len())?;
                seen.insert(row);
                work.push(&mut rows, row)?;
            }
        }
        // Each row is placed by its subject and by its object. A stable sort
        // needs room for half of the rows.
        work.steps(rows.len().saturating_mul(2))?;
        let kept = bytes_of::<(NodeId, NodeId)>(rows.len())
            .saturating_add(bytes_of::<[NodeId; 3]>(rows.len()))
            .saturating_add(bytes_of::<usize>(graph.len()));
        work.hold(kept.saturating_add(bytes_of::<[NodeId; 3]>(rows.len())))?;
        graph.into = rows.iter().map(|&[s, p, o]| [o, p, s]).collect();
        graph
            .into
            .sort_by_key(|&[object, predicate, _]| (object, predicate));
        rows.sort_by_key(|&[subject, _, _]| subject);
        graph.leaving = vec![0; graph.len()];
        graph.out.reserve_exact(rows.len());
        for &[subject, predicate, object] in &rows {
            graph.out.push((predicate, object));
            if let Some(end) = graph.leaving.get_mut(subject as usize) {
                *end = graph.out.len();
            }
        }
        // A node without a triple of its own ends where the one before does.
        let mut end = 0;
        for slot in &mut graph.leaving {
            end = end.max(*slot);
            *slot = end;
        }
        let named = lists_bytes::<Term<'a>>(1, graph.len())
            .saturating_add(map_bytes::<(Key<'a>, NodeId)>(graph.len()));
        graph.memory = work.end(kept.saturating_add(named));
        Ok(graph)
    }

    /// The bytes that stay held in the account of the graph. The caller gives
    /// them back when it drops the graph.
    #[must_use]
    pub const fn memory(&self) -> u64 {
        self.memory
    }

    /// The number of a predicate, or `None` when the graph has no such IRI.
    pub(crate) fn predicate(&self, name: &str) -> Option<NodeId> {
        self.terms.ids.get(&Key::Iri(name)).copied()
    }

    pub(crate) const fn len(&self) -> usize {
        self.terms.list.len()
    }

    /// The terms, each numbered by its place.
    pub(crate) const fn terms(&self) -> &Terms<'a> {
        &self.terms
    }

    /// The text of a predicate.
    pub(crate) fn name(&self, id: NodeId) -> &'a str {
        match self.terms.get(id) {
            Some(Term::Iri(name)) => name,
            _ => "",
        }
    }

    /// The predicate and the object of each triple that leaves a node.
    pub(crate) fn leaving(&self, node: NodeId) -> &[(NodeId, NodeId)] {
        let at = node as usize;
        let Some(&end) = self.leaving.get(at) else {
            return &[];
        };
        let start = at.checked_sub(1).and_then(|at| self.leaving.get(at));
        self.out
            .get(start.copied().unwrap_or(0)..end)
            .unwrap_or_default()
    }

    /// The triples with a predicate that point at a node, each with its
    /// subject last.
    pub(crate) fn entering(&self, node: NodeId, predicate: NodeId) -> &[[NodeId; 3]] {
        let wanted = (node, predicate);
        let start = self.into.partition_point(|&[o, p, _]| (o, p) < wanted);
        let end = self.into.partition_point(|&[o, p, _]| (o, p) <= wanted);
        self.into.get(start..end).unwrap_or_default()
    }
}

/// The stop at more terms than a number can tell apart.
const fn wide() -> Stop {
    Stop::BudgetExhausted(Bound {
        name: Quantity::Memory.name(),
        limit: ADDRESSABLE,
        observed: u64::MAX,
    })
}

/// A term still to be numbered, or one whose parts have their numbers.
enum Item<'a> {
    Read(Term<'a>),
    Build(Term<'a>),
}

/// The key of a term that nests nothing, or the content of a triple term.
enum Read<'a> {
    Key(Key<'a>),
    Parts(Triple<'a>),
}

fn read(term: Term<'_>) -> Read<'_> {
    Read::Key(match term {
        Term::Iri(text) => Key::Iri(text),
        Term::Blank(label) => Key::Blank(label),
        Term::Literal(literal) => Key::Literal(
            literal.lexical,
            literal.datatype,
            literal.language.map(Tag),
            literal
                .direction
                .map(|direction| direction == Direction::RightToLeft),
        ),
        Term::Triple(content) => return Read::Parts(*content),
        Term::Built(built) => return Read::Parts(built.triple()),
    })
}

/// A range of positions stated in the width of a number.
pub(crate) const fn range(start: u32, end: u32) -> Range<usize> {
    start as usize..end as usize
}
