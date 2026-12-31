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

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{bytes_of, lists_bytes, map_bytes};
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

/// A variable that a body and its head share, with its places in each.
struct Shared<P> {
    read: Vec<P>,
    written: Vec<P>,
}

impl<P> Default for Shared<P> {
    fn default() -> Self {
        Self {
            read: Vec::new(),
            written: Vec::new(),
        }
    }
}

/// The places of a rule.
struct Law<'a, P> {
    position: u32,
    rule: &'a Rule,
    /// The shared variables in order.
    shared: BTreeMap<u32, Shared<P>>,
    /// The places of each existential variable in order.
    created: Vec<Vec<P>>,
}

/// The rules with the shared variables that read each slot.
pub(crate) struct Analysis<'a, P> {
    theory: &'a PreparedTheory,
    laws: Vec<Law<'a, P>>,
    readers: BTreeMap<Slot, BTreeSet<(usize, u32)>>,
}

/// The places of a reach by slot.
type Sites<P> = BTreeMap<Slot, BTreeSet<P>>;

/// The reach of one existential variable, with the rules that create a
/// witness for one of its witnesses.
struct Reached<P> {
    sites: Sites<P>,
    needed: Vec<usize>,
}

/// The finished reach of one existential variable.
pub(crate) struct Found<P> {
    pub(crate) rule: u32,
    pub(crate) variable: u32,
    pub(crate) places: Sites<P>,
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
    let analysis = Analysis::read(theory, read, desk)?;
    let mark = desk.memory.held();
    match analysis.reaches(None, desk)? {
        Ok(found) => {
            let reaches = listed(theory, found, desk)?;
            return Ok(Some(Argument::Joint(reaches.into())));
        }
        Err(rule) => refusals.record(Criterion::JointAcyclicity, rule),
    }
    desk.memory.rewind(mark, desk.meter);
    let mut blocks = Vec::new();
    match analysis.reaches(Some(&mut blocks), desk)? {
        Ok(found) => {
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
    drop((analysis, blocks));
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
        let number = found.places.values().map(BTreeSet::len).sum();
        let listed = bytes_of::<(Content, Position, Position)>(number);
        desk.memory.hold(listed, desk.meter)?;
        let mut positions = Vec::with_capacity(number);
        for position in found.places.into_values().flatten() {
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
        let listed = bytes_of::<Law<'_, P>>(theory.rules().len());
        desk.memory.hold(listed, desk.meter)?;
        let mut laws = Vec::with_capacity(theory.rules().len());
        let mut readers: BTreeMap<Slot, BTreeSet<_>> = BTreeMap::new();
        for (law, rule) in theory.rules().iter().enumerate() {
            desk.meter.reserve(1)?;
            let position =
                u32::try_from(law).map_err(|_overflow| Halt::Failed(Mismatch::Length))?;
            let written = places(position, rule, &rule.head, desk)?;
            let read = places(position, rule, &rule.body, desk)?;
            // The variables are parted into two maps, and each has a list of
            // the places in the head and one of those in the body.
            let number = written.len();
            let parted = map_bytes::<(u32, Shared<P>)>(number).saturating_mul(2);
            let heads = lists_bytes::<P>(number, number);
            let bodies = lists_bytes::<P>(number, read.len());
            let made = usize::try_from(rule.existentials).unwrap_or(usize::MAX);
            for listed in [parted, heads, bodies, bytes_of::<Vec<P>>(made)] {
                desk.memory.hold(listed, desk.meter)?;
            }
            let mut shared: BTreeMap<u32, Shared<P>> = BTreeMap::new();
            for (variable, place) in written {
                shared.entry(variable).or_default().written.push(place);
            }
            let mut created = shared.split_off(&rule.universals());
            for (variable, found) in read {
                if let Some(shared) = shared.get_mut(&variable) {
                    let place = found.slot();
                    if !readers.contains_key(&place) {
                        desk.memory.enter::<(Slot, BTreeSet<(usize, u32)>), _>(
                            readers.len(),
                            desk.meter,
                        )?;
                    }
                    let reader = readers.entry(place).or_default();
                    desk.memory
                        .enter::<(usize, u32), _>(reader.len(), desk.meter)?;
                    reader.insert((law, variable));
                    shared.read.push(found);
                }
            }
            let variables = rule.universals()..rule.universals().saturating_add(rule.existentials);
            let created = variables.map(|variable| {
                let held = created.remove(&variable);
                held.map_or_default(|held| held.written)
            });
            laws.push(Law {
                position,
                rule,
                shared,
                created: created.collect(),
            });
        }
        Ok(Self {
            theory,
            laws,
            readers,
        })
    }

    /// The reach of every existential variable, or the first rule that
    /// needs a witness of its own. With a list of blocks the criterion is
    /// the restricted one, and the blocks it rests on are added.
    pub(crate) fn reaches(
        &self,
        mut blocks: Option<&mut Vec<Block>>,
        desk: &mut Desk<'_>,
    ) -> Result<Result<Vec<Found<P>>, u32>, Halt> {
        let mut steps = Steps::default();
        let number = self.laws.iter().map(|law| law.created.len()).sum();
        let listed = bytes_of::<Vec<usize>>(self.laws.len());
        let listed = listed.saturating_add(bytes_of::<usize>(number));
        let sites = bytes_of::<(u32, u32, Sites<P>)>(number);
        desk.memory.hold(listed.saturating_add(sites), desk.meter)?;
        let mut nodes: Vec<Vec<usize>> = Vec::with_capacity(self.laws.len());
        for law in &self.laws {
            let mut own = Vec::with_capacity(law.created.len());
            for _ in &law.created {
                own.push(steps.node(desk)?);
            }
            nodes.push(own);
        }
        let mut found = Vec::with_capacity(number);
        for (law, own) in self.laws.iter().zip(&nodes) {
            for (variable, &node) in (0_u32..).zip(own) {
                let reached = self.reach(law, variable, blocks.as_deref_mut(), desk)?;
                for &needed in &reached.needed {
                    let rule = self.laws.get(needed).map(|law| law.position);
                    for &target in nodes.get(needed).into_iter().flatten() {
                        steps.link(node, (target, rule), desk)?;
                    }
                }
                found.push((law.position, variable, reached.sites));
            }
        }
        let ranks = match steps.ranks(desk)? {
            Ok(ranks) => ranks,
            Err(rule) => return Ok(Err(rule)),
        };
        desk.memory
            .hold(bytes_of::<Found<P>>(found.len()), desk.meter)?;
        let found = found.into_iter().zip(ranks);
        let found = found.map(|((rule, variable, places), rank)| Found {
            rule,
            variable,
            places,
            rank,
        });
        Ok(Ok(found.collect()))
    }

    /// Follows the witnesses of one existential variable.
    fn reach(
        &self,
        creator: &Law<'_, P>,
        witness: u32,
        mut blocks: Option<&mut Vec<Block>>,
        desk: &mut Desk<'_>,
    ) -> Result<Reached<P>, Halt> {
        let mut reached = Reached {
            sites: Sites::new(),
            needed: Vec::new(),
        };
        let place = usize::try_from(witness).ok();
        let created = place.and_then(|place| creator.created.get(place));
        let created = created.map_or(&[][..], Vec::as_slice);
        let mut open: Vec<&P> = Vec::new();
        desk.memory.grow(&mut open, created.len(), desk.meter)?;
        open.extend(created);
        // The body places of a reader that no site feeds yet. A reader is
        // followed when its last one is met.
        let mut unmet: BTreeMap<(usize, u32), Vec<&P>> = BTreeMap::new();
        while let Some(found) = open.pop() {
            desk.meter.reserve(1)?;
            let place = found.slot();
            if !reached.sites.contains_key(&place) {
                desk.memory
                    .enter::<(Slot, BTreeSet<P>), _>(reached.sites.len(), desk.meter)?;
            }
            let sites = reached.sites.entry(place).or_default();
            if sites.contains(found) {
                continue;
            }
            desk.memory.enter::<P, _>(sites.len(), desk.meter)?;
            desk.memory.hold(found.boxed(), desk.meter)?;
            sites.insert(found.clone());
            for &(number, variable) in self.readers.get(&place).into_iter().flatten() {
                desk.meter.reserve(1)?;
                let law = self.laws.get(number);
                let shared = law.and_then(|law| Some((law, law.shared.get(&variable)?)));
                let Some((law, shared)) = shared else {
                    continue;
                };
                let reader = (number, variable);
                if !unmet.contains_key(&reader) {
                    let places = bytes_of::<&P>(shared.read.len());
                    desk.memory
                        .enter::<((usize, u32), Vec<&P>), _>(unmet.len(), desk.meter)?;
                    desk.memory.hold(places, desk.meter)?;
                    desk.meter.reserve(shared.read.len() as u64)?;
                }
                let places = unmet
                    .entry(reader)
                    .or_insert_with(|| shared.read.iter().collect());
                if places.is_empty() || !meets(found, places, desk)? {
                    continue;
                }
                if !law.created.is_empty() {
                    if let Some(blocks) = blocks.as_deref_mut() {
                        let firing = Firing {
                            creator: (creator.position, creator.rule),
                            witness,
                            rule: (law.position, law.rule),
                            variable,
                        };
                        if let Some(block) = blocks::search(self.theory, firing, desk)? {
                            desk.memory.grow(blocks, 1, desk.meter)?;
                            blocks.push(block);
                            continue;
                        }
                    }
                    desk.memory.grow(&mut reached.needed, 1, desk.meter)?;
                    reached.needed.push(number);
                }
                desk.memory
                    .grow(&mut open, shared.written.len(), desk.meter)?;
                open.extend(&shared.written);
            }
        }
        Ok(reached)
    }
}

/// Takes out the places that a row written at a new site can be read at, and
/// says whether none is left.
fn meets<P: Place>(site: &P, unmet: &mut Vec<&P>, desk: &mut Desk<'_>) -> Result<bool, Halt> {
    let slot = site.slot();
    let mut place = 0;
    while let Some(&read) = unmet.get(place) {
        desk.meter.reserve(1)?;
        if read.slot() == slot && site.feeds(read, desk)? {
            unmet.swap_remove(place);
        } else {
            place += 1;
        }
    }
    Ok(unmet.is_empty())
}
