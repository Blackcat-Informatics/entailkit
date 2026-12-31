// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The search for a certificate of joint acyclicity, restricted or not.
//!
//! The reach of an existential variable begins with the positions its rule
//! writes it at. When every body literal that holds a shared variable of
//! some rule can read it in the reach, the positions its head writes that
//! variable at join the reach, and each existential variable of the rule
//! needs the one of the reach. The rules are jointly acyclic when no
//! existential variable needs itself. The restricted criterion skips a rule
//! for a variable that a block covers.
//!
//! The walk is over any kind of place. Joint acyclicity takes positions, and
//! the module `superweak` takes the atoms of the rules.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Scratch, bytes_of, lists_bytes, map_bytes};
use entailkit_datalog::Halt;
use entailkit_evidence::{Argument, Block, Criterion, Mismatch, Position, Reach, Refusals};
use entailkit_ir::{PreparedTheory, Rule, SignedAtom};
use entailkit_terms::TermId;

use crate::acyclicity::{Content, Desk, Slot, compatible, content, places};
use crate::blocks::{self, Firing};
use crate::cycles::Steps;

/// A place that a variable stands at in an atom of a rule.
pub(crate) trait Place: Clone + Ord {
    /// The slot of the signed relation of the atom.
    fn slot(&self) -> Slot;

    /// The bytes that a copy requests.
    fn boxed(&self) -> u64;

    /// Whether some row can be written at this place of a head and read at
    /// a place of a body.
    fn feeds(&self, read: &Self, desk: &mut Desk<'_>) -> Result<bool, Halt>;
}

impl Place for Position {
    fn slot(&self) -> Slot {
        (self.sign, self.relation, self.slot)
    }

    fn boxed(&self) -> u64 {
        bytes_of::<Option<TermId>>(self.constants.len())
    }

    fn feeds(&self, read: &Self, desk: &mut Desk<'_>) -> Result<bool, Halt> {
        let width = self.constants.len() as u64;
        desk.meter.reserve(width.saturating_add(1))?;
        Ok(compatible(self, read))
    }
}

/// A shared variable of a rule: one that its body and its head hold.
struct Reader<P> {
    /// The number of the rule.
    law: usize,
    variable: u32,
    /// The places the body reads it at.
    read: Vec<P>,
    /// How many places the readers before this one read.
    before: usize,
    /// The numbers of the places the head writes it at.
    written: Vec<usize>,
}

/// The existential variables of a rule.
struct Law<'a> {
    position: u32,
    rule: &'a Rule,
    /// The numbers of the places of each existential variable in order.
    created: Vec<Vec<usize>>,
}

/// The number of a reader with that of one of the places it reads.
type Feed = (usize, usize);

/// The rules with their shared variables and the places of their heads.
pub(crate) struct Analysis<'a, P> {
    theory: &'a PreparedTheory,
    laws: Vec<Law<'a>>,
    /// In the order of their rules and variables.
    readers: Vec<Reader<P>>,
    /// The readers of each slot in order.
    slots: BTreeMap<Slot, Vec<usize>>,
    /// Each place of a head once.
    places: Vec<P>,
    /// What each place of a head feeds, once a walk has met it.
    feeds: Vec<Option<Vec<Feed>>>,
    /// The memory of the lists in `feeds`, which outlive a walk.
    memory: Scratch,
}

/// What a walk has met. Each entry holds the number of the last walk that
/// met it, so that the next walk begins without clearing them.
struct Marks {
    walk: u32,
    places: Vec<u32>,
    /// The places that the readers read, reader after reader.
    reads: Vec<u32>,
    /// With the number of places of each reader still to be met.
    readers: Vec<(u32, usize)>,
}

/// The blocks that the search for a cycle of one step came upon, by the
/// number of the existential variable and that of the reader.
type Kept = BTreeMap<(usize, usize), Block>;

/// What a walk does at a rule that creates a witness.
enum Creating<'b> {
    /// Follows it.
    Follow,
    /// Searches for a block where it is the rule the walk began from, and
    /// goes past it otherwise.
    Own(&'b mut Kept),
    /// Follows it where the search finds no block.
    Unblocked(&'b mut Kept, &'b mut Vec<Block>),
}

/// The places a witness reaches, by number, with the rules that create a
/// witness for one of its witnesses.
struct Reached {
    places: Vec<usize>,
    needed: Vec<usize>,
}

/// The finished reach of one existential variable.
pub(crate) struct Found<P> {
    pub(crate) rule: u32,
    pub(crate) variable: u32,
    pub(crate) places: Vec<P>,
    pub(crate) rank: u32,
}

/// Argues that the rules are jointly acyclic, or that they are once the
/// firings that never happen are left out. Returns `None` for rules that
/// neither criterion covers. Each that does not is recorded.
pub(crate) fn argue(
    theory: &PreparedTheory,
    refusals: &mut Refusals,
    desk: &mut Desk<'_>,
) -> Result<Option<Argument>, Halt> {
    let start = desk.memory.held();
    let read = |_: u32, rule: &Rule, atoms: &[SignedAtom], desk: &mut Desk<'_>| {
        places(theory, rule, atoms, desk)
    };
    let mut analysis = Analysis::read(theory, read, desk)?;
    let mark = desk.memory.held();
    match analysis.reaches(None, desk)? {
        Ok(found) => {
            analysis.end(desk);
            let reaches = listed(theory, found, desk)?;
            return Ok(Some(Argument::Joint(reaches.into())));
        }
        Err(rule) => refusals.record(Criterion::JointAcyclicity, rule),
    }
    desk.memory.rewind(mark, desk.meter);
    let mut blocks = Vec::new();
    match analysis.reaches(Some(&mut blocks), desk)? {
        Ok(found) => {
            analysis.end(desk);
            let reaches = listed(theory, found, desk)?;
            // The list of blocks moves to a space of its own number.
            desk.memory
                .hold(bytes_of::<Block>(blocks.len()), desk.meter)?;
            return Ok(Some(Argument::Restricted {
                reaches: reaches.into(),
                blocks: blocks.into(),
            }));
        }
        Err(rule) => refusals.record(Criterion::RestrictedJointAcyclicity, rule),
    }
    analysis.end(desk);
    drop(blocks);
    desk.memory.rewind(start, desk.meter);
    Ok(None)
}

/// The reaches of a certificate, each with its positions in the order of
/// their content.
fn listed(
    theory: &PreparedTheory,
    found: Vec<Found<Position>>,
    desk: &mut Desk<'_>,
) -> Result<Vec<Reach>, Halt> {
    desk.memory
        .hold(bytes_of::<Reach>(found.len()), desk.meter)?;
    let mut reaches = Vec::with_capacity(found.len());
    for found in found {
        let number = found.places.len();
        let listed = bytes_of::<(Content, Position, Position)>(number);
        desk.memory.hold(listed, desk.meter)?;
        let mut positions = Vec::with_capacity(number);
        for position in found.places {
            positions.push((content(theory, &position, desk)?, position));
        }
        positions.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
        let positions = positions.into_iter().map(|(_, position)| position);
        reaches.push(Reach {
            rule: found.rule,
            variable: found.variable,
            positions: positions.collect(),
            rank: found.rank,
        });
    }
    Ok(reaches)
}

impl<'a, P: Place> Analysis<'a, P> {
    /// Reads the rules of a theory, with the places of the variables of
    /// some atoms as a function of the position of their rule gives them.
    pub(crate) fn read(
        theory: &'a PreparedTheory,
        places: impl Fn(u32, &'a Rule, &'a [SignedAtom], &mut Desk<'_>) -> Result<Vec<(u32, P)>, Halt>,
        desk: &mut Desk<'_>,
    ) -> Result<Self, Halt> {
        let listed = bytes_of::<Law<'_>>(theory.rules().len());
        desk.memory.hold(listed, desk.meter)?;
        let mut laws = Vec::with_capacity(theory.rules().len());
        let mut readers: Vec<Reader<P>> = Vec::new();
        let mut before = 0_usize;
        let mut slots: BTreeMap<Slot, Vec<usize>> = BTreeMap::new();
        let mut numbers: BTreeMap<P, usize> = BTreeMap::new();
        for (law, rule) in theory.rules().iter().enumerate() {
            desk.meter.reserve(1)?;
            let position =
                u32::try_from(law).map_err(|_overflow| Halt::Failed(Mismatch::Length))?;
            let written = places(position, rule, &rule.head, desk)?;
            let read = places(position, rule, &rule.body, desk)?;
            // The variables are parted into two maps, and each has a list of
            // the places in the head and one of those in the body.
            let number = written.len();
            let parted = map_bytes::<(u32, (Vec<P>, Vec<usize>))>(number).saturating_mul(2);
            let heads = lists_bytes::<usize>(number, number);
            let bodies = lists_bytes::<P>(number, read.len());
            let made = usize::try_from(rule.existentials).unwrap_or(usize::MAX);
            for listed in [parted, heads, bodies, bytes_of::<Vec<usize>>(made)] {
                desk.memory.hold(listed, desk.meter)?;
            }
            let mut shared: BTreeMap<u32, (Vec<P>, Vec<usize>)> = BTreeMap::new();
            for (variable, place) in written {
                let next = numbers.len();
                let number = if let Some(&number) = numbers.get(&place) {
                    number
                } else {
                    desk.memory.enter::<(P, usize), _>(next, desk.meter)?;
                    numbers.insert(place, next);
                    next
                };
                shared.entry(variable).or_default().1.push(number);
            }
            let mut created = shared.split_off(&rule.universals());
            for (variable, place) in read {
                if let Some((read, _)) = shared.get_mut(&variable) {
                    read.push(place);
                }
            }
            desk.memory.grow(&mut readers, shared.len(), desk.meter)?;
            for (variable, (read, written)) in shared {
                list(&mut slots, readers.len(), &read, desk)?;
                let number = read.len();
                readers.push(Reader {
                    law,
                    variable,
                    read,
                    before,
                    written,
                });
                before = before.saturating_add(number);
            }
            let variables = rule.universals()..rule.universals().saturating_add(rule.existentials);
            let created = variables.map(|variable| {
                let held = created.remove(&variable);
                held.map_or_default(|(_, written)| written)
            });
            laws.push(Law {
                position,
                rule,
                created: created.collect(),
            });
        }
        let number = numbers.len();
        let listed = bytes_of::<(P, usize)>(number)
            .saturating_add(bytes_of::<P>(number))
            .saturating_add(bytes_of::<Option<Vec<Feed>>>(number));
        desk.memory.hold(listed, desk.meter)?;
        let mut numbered: Vec<(P, usize)> = numbers.into_iter().collect();
        numbered.sort_unstable_by_key(|&(_, number)| number);
        Ok(Self {
            theory,
            laws,
            readers,
            slots,
            places: numbered.into_iter().map(|(place, _)| place).collect(),
            feeds: (0..number).map(|_| None).collect(),
            memory: Scratch::default(),
        })
    }

    /// Gives back the memory of what the walks found.
    pub(crate) fn end(self, desk: &mut Desk<'_>) {
        let Self { feeds, memory, .. } = self;
        drop(feeds);
        memory.end(desk.meter);
    }

    /// The reach of every existential variable, or a rule that needs a
    /// witness of its own. With a list of blocks the criterion is the
    /// restricted one, and the blocks it rests on are added.
    ///
    /// Without blocks the rule is the first such rule. With them it is the
    /// first that needs its own witness directly, where there is one. That
    /// search comes before the search for every other block, which most
    /// rules that are refused then do not need.
    pub(crate) fn reaches(
        &mut self,
        mut blocks: Option<&mut Vec<Block>>,
        desk: &mut Desk<'_>,
    ) -> Result<Result<Vec<Found<P>>, u32>, Halt> {
        let mut steps = Steps::default();
        let number = self.laws.iter().map(|law| law.created.len()).sum();
        let listed = bytes_of::<Vec<usize>>(self.laws.len());
        let listed = listed.saturating_add(bytes_of::<usize>(number));
        let found = bytes_of::<((usize, u32), Vec<usize>)>(number);
        desk.memory.hold(listed.saturating_add(found), desk.meter)?;
        let mut nodes: Vec<Vec<usize>> = Vec::with_capacity(self.laws.len());
        let mut starts = Vec::with_capacity(number);
        desk.memory
            .hold(bytes_of::<(usize, u32)>(number), desk.meter)?;
        for (law, held) in self.laws.iter().enumerate() {
            let mut own = Vec::with_capacity(held.created.len());
            for (variable, _) in (0_u32..).zip(&held.created) {
                own.push(steps.node(desk)?);
                starts.push((law, variable));
            }
            nodes.push(own);
        }
        let mut marks = self.marks(desk)?;
        let mut kept = Kept::new();
        if blocks.is_some() {
            for (node, &start) in starts.iter().enumerate() {
                let mark = desk.memory.held();
                let before = kept.len();
                let creating = Creating::Own(&mut kept);
                let reached = self.reach((node, start), creating, &mut marks, desk)?;
                if !reached.needed.is_empty() {
                    let rule = self.laws.get(start.0).map(|law| law.position);
                    return rule.map(Err).ok_or(Halt::Failed(Mismatch::Length));
                }
                drop(reached);
                if kept.len() == before {
                    desk.memory.rewind(mark, desk.meter);
                }
            }
        }
        let mut found = Vec::with_capacity(number);
        for (node, &start) in starts.iter().enumerate() {
            let creating = match blocks.as_deref_mut() {
                Some(blocks) => Creating::Unblocked(&mut kept, blocks),
                None => Creating::Follow,
            };
            let reached = self.reach((node, start), creating, &mut marks, desk)?;
            for &needed in &reached.needed {
                let rule = self.laws.get(needed).map(|law| law.position);
                for &target in nodes.get(needed).into_iter().flatten() {
                    steps.link(node, (target, rule), desk)?;
                }
            }
            found.push((start, reached.places));
        }
        let ranks = match steps.ranks(desk)? {
            Ok(ranks) => ranks,
            Err(rule) => return Ok(Err(rule)),
        };
        desk.memory
            .hold(bytes_of::<Found<P>>(found.len()), desk.meter)?;
        let mut listed = Vec::with_capacity(found.len());
        for (((law, variable), numbers), rank) in found.into_iter().zip(ranks) {
            desk.meter.reserve(numbers.len() as u64)?;
            desk.memory.hold(bytes_of::<P>(numbers.len()), desk.meter)?;
            let mut places = Vec::with_capacity(numbers.len());
            for place in numbers.iter().filter_map(|&place| self.places.get(place)) {
                desk.memory.hold(place.boxed(), desk.meter)?;
                places.push(place.clone());
            }
            let law = self.laws.get(law).ok_or(Halt::Failed(Mismatch::Length))?;
            listed.push(Found {
                rule: law.position,
                variable,
                places,
                rank,
            });
        }
        Ok(Ok(listed))
    }

    /// Marks for walks over the rules, none of which has begun.
    fn marks(&self, desk: &mut Desk<'_>) -> Result<Marks, Halt> {
        let read = |reader: &Reader<P>| reader.before.saturating_add(reader.read.len());
        let reads = self.readers.last().map_or(0, read);
        let (places, readers) = (self.places.len(), self.readers.len());
        let listed = bytes_of::<u32>(places.saturating_add(reads));
        let listed = listed.saturating_add(bytes_of::<(u32, usize)>(readers));
        desk.meter.reserve(listed.div_ceil(64))?;
        desk.memory.hold(listed, desk.meter)?;
        Ok(Marks {
            walk: 0,
            places: vec![0; places],
            reads: vec![0; reads],
            readers: vec![(0, 0); readers],
        })
    }

    /// Lists what a place of a head feeds, unless an earlier walk did.
    fn feed(&mut self, place: usize, desk: &mut Desk<'_>) -> Result<(), Halt> {
        let (Some(site), Some(feeds)) = (self.places.get(place), self.feeds.get_mut(place)) else {
            return Err(Halt::Failed(Mismatch::Length));
        };
        if feeds.is_some() {
            return Ok(());
        }
        let slot = site.slot();
        let mut fed = Vec::new();
        for &number in self.slots.get(&slot).into_iter().flatten() {
            desk.meter.reserve(1)?;
            let read = self.readers.get(number).map(|reader| &reader.read);
            for (at, read) in read.into_iter().flatten().enumerate() {
                desk.meter.reserve(1)?;
                if read.slot() == slot && site.feeds(read, desk)? {
                    self.memory.grow(&mut fed, 1, desk.meter)?;
                    fed.push((number, at));
                }
            }
        }
        *feeds = Some(fed);
        Ok(())
    }

    /// Follows the witnesses of one existential variable, given by its number
    /// and by that of its rule with its place there.
    fn reach(
        &mut self,
        (node, (origin, witness)): (usize, (usize, u32)),
        mut creating: Creating<'_>,
        marks: &mut Marks,
        desk: &mut Desk<'_>,
    ) -> Result<Reached, Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        marks.walk = marks.walk.checked_add(1).ok_or(fault)?;
        let walk = marks.walk;
        let mut reached = Reached {
            places: Vec::new(),
            needed: Vec::new(),
        };
        let created = usize::try_from(witness).ok();
        let creator = self.laws.get(origin).ok_or(fault)?;
        let created = created.and_then(|witness| creator.created.get(witness));
        let mut open: Vec<usize> = Vec::new();
        let created = created.map_or(&[][..], Vec::as_slice);
        desk.memory.grow(&mut open, created.len(), desk.meter)?;
        open.extend(created);
        let creator = (creator.position, creator.rule);
        while let Some(place) = open.pop() {
            desk.meter.reserve(1)?;
            let met = marks.places.get_mut(place).ok_or(fault)?;
            if *met == walk {
                continue;
            }
            *met = walk;
            desk.memory.grow(&mut reached.places, 1, desk.meter)?;
            reached.places.push(place);
            self.feed(place, desk)?;
            for &(number, at) in self.feeds.get(place).into_iter().flatten().flatten() {
                desk.meter.reserve(1)?;
                let reader = self.readers.get(number).ok_or(fault)?;
                let read = marks.reads.get_mut(reader.before + at).ok_or(fault)?;
                let left = marks.readers.get_mut(number).ok_or(fault)?;
                if *read == walk {
                    continue;
                }
                *read = walk;
                if left.0 != walk {
                    *left = (walk, reader.read.len());
                }
                left.1 = left.1.saturating_sub(1);
                // A reader is followed when its last place is met.
                if left.1 > 0 {
                    continue;
                }
                let law = self.laws.get(reader.law).ok_or(fault)?;
                if !law.created.is_empty() {
                    let firing = Firing {
                        creator,
                        witness,
                        rule: (law.position, law.rule),
                        variable: reader.variable,
                    };
                    let (key, own) = ((node, number), reader.law == origin);
                    if creating.passes(self.theory, key, firing, own, desk)? {
                        continue;
                    }
                    desk.memory.grow(&mut reached.needed, 1, desk.meter)?;
                    reached.needed.push(reader.law);
                    if matches!(creating, Creating::Own(_)) {
                        return Ok(reached);
                    }
                }
                desk.memory
                    .grow(&mut open, reader.written.len(), desk.meter)?;
                open.extend(&reader.written);
            }
        }
        Ok(reached)
    }
}

/// Lists a reader at the slot of each place it reads.
fn list<P: Place>(
    slots: &mut BTreeMap<Slot, Vec<usize>>,
    reader: usize,
    read: &[P],
    desk: &mut Desk<'_>,
) -> Result<(), Halt> {
    for place in read {
        let slot = place.slot();
        if !slots.contains_key(&slot) {
            let entries = slots.len();
            desk.memory
                .enter::<(Slot, Vec<usize>), _>(entries, desk.meter)?;
        }
        let listed = slots.entry(slot).or_default();
        if listed.last() != Some(&reader) {
            desk.memory.grow(listed, 1, desk.meter)?;
            listed.push(reader);
        }
    }
    Ok(())
}

impl Creating<'_> {
    /// Whether a walk goes past a rule that creates a witness. The key holds
    /// the number of the existential variable and that of the reader, and
    /// `own` tells whether the walk began from the rule.
    fn passes(
        &mut self,
        theory: &PreparedTheory,
        key: (usize, usize),
        firing: Firing<'_>,
        own: bool,
        desk: &mut Desk<'_>,
    ) -> Result<bool, Halt> {
        match self {
            Self::Follow => Ok(false),
            Self::Own(_) if !own => Ok(true),
            Self::Own(kept) => {
                let Some(block) = blocks::search(theory, firing, desk)? else {
                    return Ok(false);
                };
                desk.memory
                    .enter::<((usize, usize), Block), _>(kept.len(), desk.meter)?;
                kept.insert(key, block);
                Ok(true)
            }
            Self::Unblocked(kept, blocks) => {
                let block = match kept.remove(&key) {
                    Some(block) => Some(block),
                    None => blocks::search(theory, firing, desk)?,
                };
                let Some(block) = block else {
                    return Ok(false);
                };
                desk.memory.grow(blocks, 1, desk.meter)?;
                blocks.push(block);
                Ok(true)
            }
        }
    }
}
