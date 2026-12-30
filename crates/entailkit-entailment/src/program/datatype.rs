// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Value premises of D and OWL RL. The terms keep their RDF identities.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::borrow::Borrow;

use entailkit_core::{HandleError, Scratch, bytes_of, map_bytes};
use entailkit_evidence::Meter;
use entailkit_ir::{Part, TermRef};
use entailkit_rdf::Literal;
use entailkit_theories::{Datatype, Unread, Value, representatives};

use super::{Fault, GraphFault, Reader, Relation};

/// Counts of distinct direct literal objects in D and OWL RL.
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

    fn roots(&mut self, meter: &mut dyn Meter) -> Result<Vec<usize>, Fault> {
        let n = self.entries.len();
        // Each comparison consumes one input. Its spelling bounds the
        // common prefix on both sides. Charge both reads and the moves
        // into scratch and back at every level, even for unequal runs.
        let levels = u64::from(n.next_power_of_two().ilog2());
        for entry in &self.entries {
            let blocks = (entry.literal.lexical.len() as u64).div_ceil(64);
            let per_level = 4 + 2 * blocks;
            meter.reserve(3_u64.saturating_add(levels.saturating_mul(per_level)))?;
        }
        let before = self.memory.held();
        let indices = bytes_of::<usize>(n);
        self.memory.hold(indices.saturating_mul(3), meter)?;
        let mut first = representatives(&self.entries, || meter.reserve(0))?;
        // The merge has dropped its order and scratch lists. Reuse one
        // reservation for the least term in each class, in a single scan.
        self.memory.rewind(before + 2 * indices, meter);
        let mut least: Vec<_> = (0..n).collect();
        let key = |i: usize| {
            let literal = self.entries[i].literal;
            (literal.datatype, literal.lexical)
        };
        for (i, &root) in first.iter().enumerate() {
            let (datatype, lexical) = key(i);
            let blocks = (datatype.len() as u64 + lexical.len() as u64).div_ceil(64);
            meter.reserve(2 + 2 * blocks)?;
            if root != i && (datatype, lexical) < key(least[root]) {
                least[root] = i;
            }
        }
        for root in &mut first {
            *root = least[*root];
        }
        drop(least);
        self.memory.rewind(before + indices, meter);
        Ok(first)
    }

    /// Lists the memberships and one representative edge per term.
    /// The reader reserves each premise before it enters the draft.
    pub(super) fn state(
        mut self,
        reader: &mut Reader<'a, '_>,
        rl: bool,
    ) -> Result<Boundary, Fault> {
        let result = self.premises(reader, rl);
        self.discard(reader.meter);
        result
    }

    fn premises(&mut self, reader: &mut Reader<'a, '_>, rl: bool) -> Result<Boundary, Fault> {
        let first = self.roots(reader.meter)?;
        if rl {
            self.discriminators(reader, &first)?;
        }
        for (i, (&root, entry)) in first.iter().zip(&self.entries).enumerate() {
            reader.meter.reserve(Datatype::ALL.len() as u64 + 1)?;
            for datatype in Datatype::ALL {
                let relation = match entry.value.member(datatype) {
                    Some(true) => Relation::Membership,
                    Some(false) if rl => Relation::Nonmember,
                    _ => continue,
                };
                let name = reader.iri(datatype.iri())?;
                reader.given(relation, &[entry.term, name])?;
            }
            if rl {
                // Match the rule constants by value without adding
                // synthetic literal terms to the graph or its counts.
                reader.meter.reserve(2)?;
                if entry.value == Value::INTEGER_ZERO {
                    reader.given(Relation::CardinalityZero, &[entry.term])?;
                } else if entry.value == Value::INTEGER_ONE {
                    reader.given(Relation::CardinalityOne, &[entry.term])?;
                }
            }
            self.boundary.classes += u64::from(root == i);
            let term = self.entries[root].term;
            reader.given(Relation::Representative, &[entry.term, term])?;
        }
        Ok(self.boundary)
    }

    /// Number the distinct values in order of the names of their least
    /// terms. Unequal numbers differ at a bit. The two bit relations
    /// therefore witness a difference without enumerating pairs. Both
    /// literal positions are bound by sameAs before a rule probes them.
    fn discriminators(
        &mut self,
        reader: &mut Reader<'a, '_>,
        first: &[usize],
    ) -> Result<(), Fault> {
        let before = self.memory.held();
        reader.meter.reserve(first.len() as u64)?;
        self.memory
            .hold(map_bytes::<(TermRef, u32)>(first.len()), reader.meter)?;
        let mut numbers = BTreeMap::new();
        for &root in first {
            numbers.insert(self.entries[root].term, 0_u32);
        }
        let mut count = 0_u32;
        for constant in reader.constants.values() {
            reader.meter.reserve(1)?;
            if let Some(n) = numbers.get_mut(constant) {
                *n = count;
                count = count.checked_add(1).ok_or(HandleError::Full)?;
            }
        }
        // All class numbers fit in a term handle. A position is a private
        // constant of the theory. It never occurs in an RDF triple.
        for bit in 0..count.saturating_sub(1).bit_width() {
            reader.meter.reserve(1)?;
            let ty = reader.ty;
            let name = BIT_NAMES[bit as usize];
            let symbol = reader.declare(Part::Symbol, name.len() as u64, |draft| {
                draft.symbol(name, ty)
            })?;
            let place = reader.declare(Part::Term, 0, |draft| draft.constant(symbol))?;
            for (entry, &root) in self.entries.iter().zip(first) {
                reader.meter.reserve(1)?;
                let n = numbers
                    .get(&self.entries[root].term)
                    .ok_or(HandleError::Full)?;
                let relation = if n & (1 << bit) == 0 {
                    Relation::Zero
                } else {
                    Relation::One
                };
                reader.given(relation, &[entry.term, place])?;
            }
        }
        drop(numbers);
        self.memory.rewind(before, reader.meter);
        Ok(())
    }
}

const BIT_NAMES: [&str; 32] = [
    "rl-value-bit-0",
    "rl-value-bit-1",
    "rl-value-bit-2",
    "rl-value-bit-3",
    "rl-value-bit-4",
    "rl-value-bit-5",
    "rl-value-bit-6",
    "rl-value-bit-7",
    "rl-value-bit-8",
    "rl-value-bit-9",
    "rl-value-bit-10",
    "rl-value-bit-11",
    "rl-value-bit-12",
    "rl-value-bit-13",
    "rl-value-bit-14",
    "rl-value-bit-15",
    "rl-value-bit-16",
    "rl-value-bit-17",
    "rl-value-bit-18",
    "rl-value-bit-19",
    "rl-value-bit-20",
    "rl-value-bit-21",
    "rl-value-bit-22",
    "rl-value-bit-23",
    "rl-value-bit-24",
    "rl-value-bit-25",
    "rl-value-bit-26",
    "rl-value-bit-27",
    "rl-value-bit-28",
    "rl-value-bit-29",
    "rl-value-bit-30",
    "rl-value-bit-31",
];
