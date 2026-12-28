// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The host admits a finite source manifest before any event arrives.

use entailkit::EpistemicEnvelope;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Policy {
    Mutable,
    Declared,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Graph {
    pub n: usize,
    pub cycle: bool,
}

impl Graph {
    pub(crate) fn edges(self) -> usize {
        if self.cycle { self.n } else { self.n - 1 }
    }

    pub(crate) fn seed(self) -> usize {
        self.edges() / 2
    }

    pub(crate) fn opposition(self) -> usize {
        self.edges() + 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Atom {
    Edge(usize, usize),
    Support,
    Opposition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    pub atom: Atom,
    pub scope: String,
    pub origin: &'static str,
    append: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Admission {
    pub graph: Graph,
    pub policy: Policy,
    pub revoked: bool,
}

fn key(slot: usize) -> u64 {
    17 + 3 * slot as u64
}

impl Admission {
    pub(crate) fn event(self, slot: usize) -> Option<Record> {
        let g = self.graph;
        let (atom, scope, origin) = if slot == g.seed() {
            if self.revoked {
                return None;
            }
            (Atom::Support, "seed".into(), "witness")
        } else if slot == g.opposition() {
            (Atom::Opposition, "deny".into(), "objection")
        } else if slot < g.opposition() {
            let i = slot - usize::from(slot > g.seed());
            (Atom::Edge(i, (i + 1) % g.n), format!("edge-{i}"), "network")
        } else {
            return None;
        };
        Some(Record {
            atom,
            scope,
            origin,
            append: self.policy == Policy::Declared && atom != Atom::Opposition,
        })
    }

    pub(crate) fn manifest(self) -> impl Iterator<Item = (usize, Record)> {
        (0..=self.graph.opposition()).filter_map(move |i| Some((i, self.event(i)?)))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Mismatch,
    DuplicateOrLate,
    AppendOnly,
    Missing,
}

// Both stores retain the original key, scope and source. Only a source
// that accepts individual corrections needs the map's removal operation.
#[derive(Debug)]
pub(crate) struct Index {
    admission: Admission,
    mutable: BTreeMap<u64, Record>,
    log: Vec<(u64, Record)>,
}

impl Index {
    pub(crate) fn new(admission: Admission) -> Self {
        Self {
            admission,
            mutable: BTreeMap::new(),
            log: Vec::new(),
        }
    }

    fn insert(&mut self, slot: usize, row: Record) -> Result<(), Refusal> {
        if self.admission.event(slot).as_ref() != Some(&row) {
            return Err(Refusal::Mismatch);
        }
        let id = key(slot);
        if row.append {
            if self.log.last().is_some_and(|(last, _)| *last >= id) {
                return Err(Refusal::DuplicateOrLate);
            }
            self.log.push((id, row));
        } else if let std::collections::btree_map::Entry::Vacant(entry) = self.mutable.entry(id) {
            entry.insert(row);
        } else {
            return Err(Refusal::DuplicateOrLate);
        }
        Ok(())
    }

    pub(crate) fn add(&mut self, slots: impl Iterator<Item = usize>) {
        for slot in slots {
            let Some(row) = self.admission.event(slot) else {
                unreachable!("the trace only inserts admitted events");
            };
            assert_eq!(self.insert(slot, row), Ok(()));
        }
    }

    pub(crate) fn remove(&mut self, slot: usize) -> Result<(), Refusal> {
        let row = self.admission.event(slot).ok_or(Refusal::Mismatch)?;
        if row.append {
            return Err(Refusal::AppendOnly);
        }
        self.mutable.remove(&key(slot)).ok_or(Refusal::Missing)?;
        Ok(())
    }

    pub(crate) fn selected(&self) -> EpistemicEnvelope {
        let mut scopes = BTreeSet::from(["base".into()]);
        for row in self.mutable.values().chain(self.log.iter().map(|(_, r)| r)) {
            assert!(scopes.insert(row.scope.clone().into_boxed_str()));
        }
        EpistemicEnvelope { scopes }
    }
}

pub(crate) fn controls(graph: Graph) -> crate::Result<()> {
    let grant = Admission {
        graph,
        policy: Policy::Declared,
        revoked: false,
    };
    let row = grant.event(0).ok_or("missing first edge")?;
    let mut index = Index::new(grant);
    for changed in [
        Record {
            origin: "other",
            ..row.clone()
        },
        Record {
            atom: Atom::Support,
            ..row.clone()
        },
        Record {
            scope: "deny".into(),
            ..row.clone()
        },
        Record {
            append: false,
            ..row.clone()
        },
    ] {
        assert_eq!(index.insert(0, changed), Err(Refusal::Mismatch));
    }
    assert_eq!(index.selected().scopes.len(), 1);
    index.add(1..2);
    assert_eq!(index.insert(0, row), Err(Refusal::DuplicateOrLate));
    assert_eq!(index.remove(1), Err(Refusal::AppendOnly));
    let mut restricted = Index::new(Admission {
        revoked: true,
        ..grant
    });
    let seed = grant.event(graph.seed()).ok_or("missing seed")?;
    assert_eq!(
        restricted.insert(graph.seed(), seed),
        Err(Refusal::Mismatch)
    );
    assert_eq!(restricted.selected().scopes.len(), 1);
    Ok(())
}
