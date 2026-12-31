// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Value premises of D and OWL RL. The terms keep their RDF identities.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::borrow::Borrow;

use entailkit_core::{HandleError, Scratch, bytes_of, map_bytes};
use entailkit_evidence::Meter;
use entailkit_ir::TermRef;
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

    /// States the kind of the value of each term, what each kind belongs to
    /// and one representative edge per term. Under OWL RL it also states
    /// the digits that tell two values apart.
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
        let mut kinds: BTreeMap<Kind, TermRef> = BTreeMap::new();
        for (i, (&root, entry)) in first.iter().zip(&self.entries).enumerate() {
            reader.meter.reserve(Datatype::ALL.len() as u64 + 1)?;
            let kind = Kind::of(&entry.value, rl);
            let name = if let Some(&known) = kinds.get(&kind) {
                known
            } else {
                self.memory
                    .enter::<(Kind, TermRef), _>(kinds.len(), reader.meter)?;
                let name = kind.state(reader)?;
                kinds.insert(kind, name);
                name
            };
            reader.given(Relation::Kind, &[entry.term, name])?;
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
    /// terms, and state the high and the low digit of each number. Unequal
    /// numbers differ in a digit, and unequal digits differ at a bit. The
    /// bits are stated once per digit, so the rows that witness every
    /// difference are one per term and a number near the square root of
    /// that of the values.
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
        // One value differs from no other.
        let last = count.saturating_sub(1);
        if last > 0 {
            let width = last.bit_width().div_ceil(2);
            let digits = self.digits(reader, width)?;
            for (entry, root) in self.entries.iter().zip(first) {
                reader.meter.reserve(1)?;
                let term = self.entries[*root].term;
                let n = *numbers.get(&term).ok_or(HandleError::Full)?;
                let [high, low] =
                    [n >> width, n & low_bits(width)].map(|digit| digits[digit as usize]);
                reader.given(Relation::Digits, &[entry.term, high, low])?;
            }
        }
        drop(numbers);
        self.memory.rewind(before, reader.meter);
        Ok(())
    }

    /// States the bits of each digit of a width, which is at most 16, and
    /// returns the constants of the digits. The high digits are among them,
    /// because no number has more high bits than low bits.
    fn digits(&mut self, reader: &mut Reader<'a, '_>, width: u32) -> Result<Vec<TermRef>, Fault> {
        let greatest = low_bits(width);
        let count = greatest as usize + 1;
        self.memory.hold(bytes_of::<TermRef>(count), reader.meter)?;
        let mut digits = Vec::with_capacity(count);
        for digit in 0..=greatest {
            digits.push(reader.private(format_args!("rl-digit-{digit}"))?);
        }
        for bit in 0..width {
            let place = reader.private(format_args!("rl-digit-bit-{bit}"))?;
            for (n, &digit) in digits.iter().enumerate() {
                let relation = if n & (1 << bit) == 0 {
                    Relation::Zero
                } else {
                    Relation::One
                };
                reader.given(relation, &[digit, place])?;
            }
        }
        Ok(digits)
    }
}

/// The number whose binary form is a number of ones.
const fn low_bits(width: u32) -> u32 {
    (1 << width) - 1
}

/// The datatypes whose value spaces are known to contain a value, and those
/// known not to. The bit of a datatype is its place in [`Datatype::ALL`]. A
/// datatype in neither set has an unknown membership.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Kind {
    members: u32,
    outside: u32,
}

const _: () = assert!(
    Datatype::ALL.len() <= 32,
    "a kind has a bit for each datatype"
);

impl Kind {
    /// The kind of a value. No rule of D reads what a value lies outside.
    fn of(value: &Value<'_>, rl: bool) -> Self {
        let mut kind = Self {
            members: 0,
            outside: 0,
        };
        for (place, datatype) in Datatype::ALL.into_iter().enumerate() {
            match value.member(datatype) {
                Some(true) => kind.members |= 1 << place,
                Some(false) if rl => kind.outside |= 1 << place,
                _ => {}
            }
        }
        kind
    }

    /// States what the kind belongs to and lies outside. Its name holds both
    /// sets, so it does not depend on the order of the graph.
    fn state(self, reader: &mut Reader<'_, '_>) -> Result<TermRef, Fault> {
        let Self { members, outside } = self;
        let name = reader.private(format_args!("value-kind-{members:08x}-{outside:08x}"))?;
        for (place, datatype) in Datatype::ALL.into_iter().enumerate() {
            let relation = if members & (1 << place) != 0 {
                Relation::KindMember
            } else if outside & (1 << place) != 0 {
                Relation::KindOutside
            } else {
                continue;
            };
            let datatype = reader.iri(datatype.iri())?;
            reader.given(relation, &[name, datatype])?;
        }
        Ok(name)
    }
}
