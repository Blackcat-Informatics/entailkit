// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Value premises of the D profile. The terms keep their RDF identities.

use alloc::vec::Vec;
use core::borrow::Borrow;

use entailkit_core::{Scratch, bytes_of};
use entailkit_evidence::Meter;
use entailkit_ir::TermRef;
use entailkit_rdf::Literal;
use entailkit_theories::{Datatype, Unread, Value, representatives};

use super::{Fault, GraphFault, Reader, Relation};

/// Counts of distinct direct literal objects in the D profile.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Boundary {
    /// Literal terms outside the map, including tagged literals.
    pub outside: u64,
    /// Terms whose declared datatype is supported but whose lexical
    /// mapping lies outside the fragment.
    pub restricted: u64,
    /// Terms with an admitted data value.
    pub admitted: u64,
    /// Different values among the admitted terms.
    pub classes: u64,
}

#[derive(Debug)]
struct Entry<'a> {
    literal: Literal<'a>,
    term: TermRef,
    value: Value<'a>,
}

impl<'a> Borrow<Value<'a>> for Entry<'a> {
    fn borrow(&self) -> &Value<'a> {
        &self.value
    }
}

/// The reader offers each distinct direct literal object once.
#[derive(Debug, Default)]
pub(super) struct Values<'a> {
    entries: Vec<Entry<'a>>,
    memory: Scratch,
    boundary: Boundary,
}

impl<'a> Values<'a> {
    pub(super) fn insert(
        &mut self,
        literal: Literal<'a>,
        term: TermRef,
        meter: &mut dyn Meter,
    ) -> Result<(), Fault> {
        let size = literal.lexical.len() as u64;
        meter.reserve(1 + size.div_ceil(64))?;
        let Some(datatype) = Datatype::named(literal.datatype)
            .filter(|_| literal.language.is_none() && literal.direction.is_none())
        else {
            self.boundary.outside += 1;
            return Ok(());
        };
        let before = self.memory.held();
        self.memory
            .hold(datatype.value_bytes(literal.lexical), meter)?;
        match Value::read(datatype, literal.lexical) {
            Ok(value) => {
                self.memory.grow(&mut self.entries, 1, meter)?;
                self.entries.push(Entry {
                    literal,
                    term,
                    value,
                });
                self.boundary.admitted += 1;
            }
            Err(reason) => {
                self.memory.rewind(before, meter);
                if reason == Unread::IllTyped {
                    return Err(Fault::Graph(GraphFault::IllTyped(datatype)));
                }
                self.boundary.restricted += 1;
            }
        }
        Ok(())
    }

    pub(super) fn discard(self, meter: &mut dyn Meter) {
        drop(self.entries);
        self.memory.end(meter);
    }

    /// Lists the memberships and one representative edge per term.
    /// The reader reserves each premise before it enters the draft.
    pub(super) fn state(mut self, reader: &mut Reader<'a, '_>) -> Result<Boundary, Fault> {
        let n = self.entries.len();
        reader.meter.reserve((n as u64).saturating_mul(3))?;
        let before = self.memory.held();
        let indices = bytes_of::<usize>(n);
        self.memory.hold(indices.saturating_mul(3), reader.meter)?;
        // No two admitted terms have the same datatype and spelling.
        // Sorting the terms once fixes the representative across input orders.
        self.entries
            .sort_unstable_by_key(|entry| (entry.literal.datatype, entry.literal.lexical));
        let first = representatives(&self.entries);
        // The merge has dropped its order and scratch lists.
        self.memory.rewind(before + indices, reader.meter);
        for (i, (&root, entry)) in first.iter().zip(&self.entries).enumerate() {
            reader.meter.reserve(Datatype::ALL.len() as u64 + 1)?;
            for datatype in Datatype::ALL {
                if entry.value.member(datatype) == Some(true) {
                    let name = reader.iri(datatype.iri())?;
                    reader.given(Relation::Membership, &[entry.term, name])?;
                }
            }
            self.boundary.classes += u64::from(root == i);
            let term = self.entries[root].term;
            reader.given(Relation::Representative, &[entry.term, term])?;
        }
        drop(first);
        let boundary = self.boundary;
        self.discard(reader.meter);
        Ok(boundary)
    }
}
