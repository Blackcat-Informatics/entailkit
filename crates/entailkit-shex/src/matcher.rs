// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Whether triples can be given to the slots of a shape so that its triple
//! expression matches.
//!
//! For a count of triples at each slot, the numbers of times that an
//! occurrence can be used form an interval. The interval of a whole follows
//! from those of its parts: `EachOf` intersects them, `OneOf` adds them, and a
//! repetition divides. The expression matches when that of the root holds one.
//!
//! With a range of counts at each slot, the interval holds just the numbers
//! that some counts in the ranges reach. A triple that may go to several slots
//! widens the range of each, which then bounds what is possible, and an empty
//! interval refuses every choice left.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{bytes_of, map_bytes};

use crate::Fault;
use crate::compile::{Body, Occurrence};
use crate::graph::range;
use crate::syntax::{Schema, TripleExpr};
use crate::work::Work;

/// The slot of a triple that no slot takes.
pub(crate) const LEFT: u32 = u32::MAX;

/// The most failed states that a search keeps, and the most bytes. Neither
/// changes an answer: a search that keeps no more repeats some work.
const KEPT: usize = 1024;
const KEPT_BYTES: u64 = 64 * 1024;

/// The least and the most triples at a slot.
type Count = (u64, u64);

/// A set of consecutive numbers. No `most` means that it has no end.
#[derive(Clone, Copy)]
struct Interval {
    least: u64,
    most: Option<u64>,
}

impl Interval {
    fn checked(least: u64, most: Option<u64>) -> Option<Self> {
        most.is_none_or(|most| least <= most)
            .then_some(Self { least, most })
    }

    fn intersect(self, other: Self) -> Option<Self> {
        let most = match (self.most, other.most) {
            (None, most) | (most, None) => most,
            (Some(left), Some(right)) => Some(left.min(right)),
        };
        Self::checked(self.least.max(other.least), most)
    }

    /// The sums of a number of each. A sum past the range of a number keeps
    /// the greatest one.
    fn sum(self, other: Self) -> Self {
        let mosts = self.most.zip(other.most);
        Self {
            least: self.least.saturating_add(other.least),
            most: mosts.map(|(left, right)| left.saturating_add(right)),
        }
    }

    /// The numbers of repetitions, each of `min` to `max` uses, whose uses
    /// can add up to a number of the interval.
    fn repeated(self, min: u64, max: Option<u64>) -> Option<Self> {
        // Repetitions of no use have no most.
        let most = self.most.and_then(|most| most.checked_div(min));
        let least = match (self.least, max) {
            (0, _) => 0,
            (_, None) => 1,
            (least, Some(max)) => least.checked_div(max)? + u64::from(least % max > 0),
        };
        Self::checked(least, most)
    }
}

/// The matching of one body, with the interval of each occurrence as room
/// that every test reuses.
pub(crate) struct Matcher<'p> {
    schema: &'p Schema,
    body: &'p Body,
    room: Vec<Interval>,
}

/// The slots that each triple may take.
pub(crate) struct Choices<'c> {
    /// The slots, triple after triple, each run in ascending order.
    pub(crate) slots: &'c [u32],
    /// The end of the run of each triple. An empty run is a triple that no
    /// slot takes.
    pub(crate) ends: &'c [u32],
    /// How many triples leave the node. They come first. Each has to take one
    /// of its slots, and a triple that enters the node may be left.
    pub(crate) leaving: usize,
}

impl Choices<'_> {
    pub(crate) fn of(&self, triple: usize) -> &[u32] {
        let start = triple.checked_sub(1).and_then(|at| self.ends.get(at));
        let end = self.ends.get(triple).copied().unwrap_or_default();
        let run = range(start.copied().unwrap_or(0), end);
        self.slots.get(run).unwrap_or_default()
    }
}

/// The slot of each triple and the triples at each slot.
pub(crate) struct Assignment {
    pub(crate) slots: Vec<u32>,
    pub(crate) counts: Vec<Count>,
}

impl<'p> Matcher<'p> {
    pub(crate) fn new(
        schema: &'p Schema,
        body: &'p Body,
        work: &mut Work<'_>,
    ) -> Result<Self, Fault> {
        work.hold_nested(bytes_of::<Interval>(body.occurrences.len()))?;
        let room = Vec::with_capacity(body.occurrences.len());
        Ok(Self { schema, body, room })
    }

    /// Whether the expression can match with some count in each range. Parts
    /// come after their whole, so one pass backward settles every occurrence.
    fn admits(&mut self, counts: &[Count], work: &mut Work<'_>) -> Result<bool, Fault> {
        let Self { schema, body, room } = self;
        work.steps(body.occurrences.len())?;
        let expr = |of: &Occurrence| schema.triples.get(of.triple.0).map(|(_, triple)| triple);
        room.clear();
        room.extend(body.occurrences.iter().map(|occurrence| {
            let sums = matches!(expr(occurrence), Some(TripleExpr::OneOf { .. }));
            Interval {
                least: 0,
                most: sums.then_some(0),
            }
        }));
        for (at, occurrence) in body.occurrences.iter().enumerate().rev() {
            let Some(&inner) = room.get(at) else {
                return Ok(false);
            };
            let uses = match expr(occurrence) {
                Some(TripleExpr::Constraint { .. }) => {
                    let count = counts.get(occurrence.first as usize);
                    let (least, most) = count.copied().unwrap_or_default();
                    Some(Interval {
                        least,
                        most: Some(most),
                    })
                }
                Some(TripleExpr::Repeat { min, max, .. }) => inner.repeated(*min, *max),
                _ => Some(inner),
            };
            let Some(uses) = uses else { return Ok(false) };
            if let Some(settled) = room.get_mut(at) {
                *settled = uses;
            }
            let whole = occurrence.whole as usize;
            let (Some(of), Some(joined)) = (body.occurrences.get(whole), room.get_mut(whole))
            else {
                // The first occurrence is part of none.
                return Ok(uses.least <= 1 && uses.most.is_none_or(|most| most >= 1));
            };
            let join = if matches!(expr(of), Some(TripleExpr::OneOf { .. })) {
                Some(joined.sum(uses))
            } else {
                joined.intersect(uses)
            };
            let Some(join) = join else { return Ok(false) };
            *joined = join;
        }
        // A shape without a triple expression asks for nothing.
        Ok(true)
    }

    /// An assignment under which the expression matches, or `None` when there
    /// is none. Triples are given slots in order, and slots are tried in
    /// order, so the first assignment found is always the same one.
    ///
    /// Only a triple that two slots could take leaves a choice. A search
    /// enters one state for each prefix of those choices that it reaches, and
    /// at most `limit` of them. An incoming triple with one slot is counted as
    /// a range and takes part in no search.
    pub(crate) fn assign(
        &mut self,
        choices: &Choices<'_>,
        limit: u64,
        work: &mut Work<'_>,
    ) -> Result<Option<Assignment>, Fault> {
        let (triples, slots) = (choices.ends.len(), self.body.slots.len());
        let steps = triples.saturating_add(slots);
        work.steps(steps.saturating_add(choices.slots.len()))?;
        work.hold_nested(bytes_of::<(u32, usize)>(triples))?;
        work.hold_nested(bytes_of::<Count>(slots))?;
        let mut found = Assignment {
            slots: vec![LEFT; triples],
            counts: vec![(0, 0); slots],
        };
        let mut open = Vec::with_capacity(triples);
        let mut ranged = false;
        for (triple, chosen) in found.slots.iter_mut().enumerate() {
            match choices.of(triple) {
                [] => {}
                &[slot] if triple < choices.leaving => {
                    *chosen = slot;
                    take(&mut found.counts, slot, true);
                }
                run => {
                    ranged |= run.len() == 1;
                    widen(&mut found.counts, run, true);
                    if run.len() > 1 {
                        open.push(triple);
                    }
                }
            }
        }
        let matches = if open.is_empty() {
            self.admits(&found.counts, work)?
        } else {
            self.search(choices, &open, &mut found, limit, work)?
        };
        if !matches {
            return Ok(None);
        }
        if ranged {
            self.settle(&mut found.counts, work)?;
            for (triple, chosen) in found.slots.iter_mut().enumerate() {
                if let &[slot] = choices.of(triple)
                    && *chosen == LEFT
                    && let Some((taken, all)) = found.counts.get_mut(slot as usize)
                    && *taken < *all
                {
                    *taken += 1;
                    *chosen = slot;
                }
            }
        }
        Ok(Some(found))
    }

    /// Gives each slot its number of triples within the ranges that the last
    /// test admitted, as the most at the slot. A whole comes before its
    /// parts, so one pass forward tells each how often it is used. Every
    /// interval holds just the numbers that its parts can reach, so none of
    /// the shares fails.
    fn settle(&self, counts: &mut [Count], work: &mut Work<'_>) -> Result<(), Fault> {
        let Self { schema, body, room } = self;
        work.steps(body.occurrences.len())?;
        work.hold_nested(bytes_of::<Count>(body.occurrences.len()))?;
        // The uses still to share among the parts, and the least that the
        // parts without a share need.
        let mut shares: Vec<Count> = Vec::with_capacity(body.occurrences.len());
        for (occurrence, uses) in body.occurrences.iter().zip(room) {
            let whole = body.occurrences.get(occurrence.whole as usize);
            let expr = whole.and_then(|whole| schema.triples.get(whole.triple.0));
            let most = uses.most.unwrap_or(u64::MAX);
            let share = match (expr, shares.get_mut(occurrence.whole as usize)) {
                (Some((_, TripleExpr::OneOf { .. })), Some((left, needed))) => {
                    *needed = needed.saturating_sub(uses.least);
                    let share = left.saturating_sub(*needed).min(most);
                    *left = left.saturating_sub(share);
                    share
                }
                (Some((_, TripleExpr::Repeat { min, max, .. })), Some(&mut (times, _))) => {
                    let all = match max {
                        Some(max) => times.saturating_mul(*max),
                        None if times == 0 => 0,
                        None => u64::MAX,
                    };
                    // Parts without a constraint can be used without end.
                    let least = times.saturating_mul(*min).max(uses.least);
                    all.min(uses.most.unwrap_or(least))
                }
                (_, Some(&mut (times, _))) => times,
                (_, None) => 1,
            };
            if let Some((_, TripleExpr::Constraint { .. })) =
                schema.triples.get(occurrence.triple.0)
                && let Some((_, all)) = counts.get_mut(occurrence.first as usize)
            {
                *all = share;
            }
            shares.push((share, uses.least));
        }
        Ok(())
    }

    fn search(
        &mut self,
        choices: &Choices<'_>,
        open: &[usize],
        found: &mut Assignment,
        limit: u64,
        work: &mut Work<'_>,
    ) -> Result<bool, Fault> {
        let Assignment {
            slots: chosen,
            counts,
        } = found;
        work.hold_nested(bytes_of::<usize>(open.len()))?;
        let mut places = vec![0_usize; open.len()];
        let mut failed = Failed::default();
        let (mut at, mut states) = (0, 0_u64);
        loop {
            if states >= limit {
                return Err(Fault::States { limit });
            }
            states += 1;
            if self.admits(counts, work)? {
                let (Some(&triple), Some(place)) = (open.get(at), places.get_mut(at)) else {
                    return Ok(true);
                };
                if !failed.holds(at, counts) {
                    widen(counts, choices.of(triple), false);
                    *place = 0;
                    at += 1;
                }
            }
            // Take the next choice of the last triple that has one left.
            loop {
                let Some(last) = at.checked_sub(1) else {
                    return Ok(false);
                };
                work.step()?;
                let (Some(&triple), Some(place)) = (open.get(last), places.get_mut(last)) else {
                    return Err(Fault::Invariant);
                };
                let Some(slot) = chosen.get_mut(triple) else {
                    return Err(Fault::Invariant);
                };
                if *slot != LEFT {
                    take(counts, *slot, false);
                    *slot = LEFT;
                }
                let run = choices.of(triple);
                // The last choice of an incoming triple is to be left.
                let more = usize::from(triple >= choices.leaving);
                if *place < run.len() + more {
                    if let Some(&choice) = run.get(*place) {
                        *slot = choice;
                        take(counts, choice, true);
                    }
                    *place += 1;
                    break;
                }
                widen(counts, run, true);
                failed.keep(last, counts, work)?;
                at = last;
            }
        }
    }
}

/// Counts a triple in or out of the least and the most at its slot.
fn take(counts: &mut [Count], slot: u32, add: bool) {
    if let Some((least, _)) = counts.get_mut(slot as usize) {
        *least = if add {
            *least + 1
        } else {
            least.saturating_sub(1)
        };
    }
    widen(counts, &[slot], add);
}

/// Counts a triple in or out of the most at each slot that it may take.
fn widen(counts: &mut [Count], run: &[u32], add: bool) {
    for &slot in run {
        if let Some((_, most)) = counts.get_mut(slot as usize) {
            *most = if add {
                *most + 1
            } else {
                most.saturating_sub(1)
            };
        }
    }
}

/// The states from which a search found no assignment. The triples that are
/// still open follow from the number of those that are not, so the counts
/// identify the state.
#[derive(Default)]
struct Failed {
    states: BTreeMap<usize, BTreeSet<Vec<Count>>>,
    kept: usize,
    bytes: u64,
}

impl Failed {
    fn holds(&self, at: usize, counts: &[Count]) -> bool {
        let states = self.states.get(&at);
        states.is_some_and(|states| states.contains(counts))
    }

    fn keep(&mut self, at: usize, counts: &[Count], work: &mut Work<'_>) -> Result<(), Fault> {
        // The state may be the first for its triple, with a set of its own.
        let bytes = bytes_of::<Count>(counts.len())
            .saturating_add(map_bytes::<Vec<Count>>(1))
            .saturating_add(map_bytes::<(usize, BTreeSet<Vec<Count>>)>(1));
        let total = self.bytes.saturating_add(bytes);
        if self.kept >= KEPT || total > KEPT_BYTES {
            return Ok(());
        }
        work.hold_nested(bytes)?;
        self.kept += 1;
        self.bytes = total;
        self.states.entry(at).or_default().insert(counts.to_vec());
        Ok(())
    }
}
