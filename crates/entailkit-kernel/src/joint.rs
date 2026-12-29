// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of joint acyclicity, restricted or not.
//!
//! The certificate states where the witnesses of each existential variable
//! can stand and an order of these variables. The check reads the
//! obligations of each such reach from every rule and looks up whether the
//! reach meets them. It extends no reach and looks for no cycle.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{bytes_of, gather_bytes, lists_bytes, map_bytes};
use entailkit_evidence::{Block, Position, Reach, Uncertain};

use crate::block::replayed;
use crate::termination::{Slot, compatible, places};
use crate::{Reader, Refusal, count};

/// The positions of a rule by variable.
struct Law {
    universals: u32,
    existentials: u32,
    body: BTreeMap<u32, Vec<Position>>,
    head: BTreeMap<u32, Vec<Position>>,
}

/// The reach of each existential variable, by its rule and its ordinal,
/// with its entry in the certificate.
type Reaches<'a> = BTreeMap<(u32, u32), (u32, &'a Reach)>;

/// Checks the reaches of a certificate and the blocks they rest on.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    reaches: &[Reach],
    blocks: &[Block],
) -> Result<(), Refusal> {
    #[cfg(feature = "construction-exercise")]
    uncovered(reader)?;
    let blocked = replayed(reader, blocks)?;
    let laws = laws(reader)?;
    let listed = listed(reader, &laws, reaches)?;
    let heads = laws.iter().flat_map(|law| law.head.values().flatten());
    reader.hold(gather_bytes::<&Position>(heads.clone().count()))?;
    let written: BTreeSet<&Position> = heads.collect();
    for (&(rule, variable), &(entry, reach)) in &listed {
        let mark = reader.mark();
        let sites = Sites::read(reader, &written, entry, reach)?;
        for (position, law) in (0_u32..).zip(&laws) {
            reader.meter.reserve(1)?;
            if position == rule {
                let created = law.universals.saturating_add(variable);
                let created = law.head.get(&created).into_iter().flatten();
                sites.hold(reader, position, created)?;
            }
            for (&shared, targets) in law.head.range(..law.universals) {
                let read = law.body.get(&shared).map_or(&[][..], Vec::as_slice);
                let key = (rule, variable, position, shared);
                if !sites.cover(reader, read)? || blocked.contains(&key) {
                    continue;
                }
                sites.hold(reader, position, targets.iter())?;
                for created in 0..law.existentials {
                    reader.meter.reserve(1)?;
                    let above = listed.get(&(position, created));
                    if above.is_none_or(|(_, above)| above.rank <= reach.rank) {
                        let rule = position;
                        return Err(Uncertain::Precedence { entry, rule }.into());
                    }
                }
            }
        }
        reader.rewind(mark);
    }
    Ok(())
}

/// Refuses a rule that builds a triple term. The certificate states no reach
/// for the construction, which counts as the variable after the existential
/// ones: two rules can build one triple term, and a reach is of one rule.
#[cfg(feature = "construction-exercise")]
fn uncovered(reader: &mut Reader<'_>) -> Result<(), Refusal> {
    let theory = reader.theory;
    reader.meter.reserve(theory.rules().len() as u64)?;
    for (rule, law) in (0_u32..).zip(theory.rules()) {
        if law.constructions > 0 {
            let variable = law.existentials;
            return Err(Uncertain::Unreached { rule, variable }.into());
        }
    }
    Ok(())
}

/// Reads the positions of every rule.
fn laws(reader: &mut Reader<'_>) -> Result<Vec<Law>, Refusal> {
    let theory = reader.theory;
    reader.hold(bytes_of::<Law>(theory.rules().len()))?;
    let mut laws = Vec::with_capacity(theory.rules().len());
    for rule in theory.rules() {
        reader.meter.reserve(1)?;
        let mut read = |atoms| -> Result<_, Refusal> {
            let mut held: BTreeMap<u32, Vec<Position>> = BTreeMap::new();
            let places = places(reader, atoms, rule)?;
            let lists = map_bytes::<(u32, Vec<Position>)>(places.len());
            let listed = lists_bytes::<Position>(places.len(), places.len());
            reader.hold(lists.saturating_add(listed))?;
            for (variable, position) in places {
                held.entry(variable).or_default().push(position);
            }
            Ok(held)
        };
        laws.push(Law {
            universals: rule.universals(),
            existentials: rule.existentials,
            body: read(&rule.body)?,
            head: read(&rule.head)?,
        });
    }
    Ok(laws)
}

/// Checks that each existential variable of the rules has one reach.
fn listed<'a>(
    reader: &mut Reader<'_>,
    laws: &[Law],
    reaches: &'a [Reach],
) -> Result<Reaches<'a>, Refusal> {
    reader.hold(map_bytes::<((u32, u32), (u32, &Reach))>(reaches.len()))?;
    let mut listed = Reaches::new();
    for (entry, reach) in reaches.iter().enumerate() {
        reader.meter.reserve(1)?;
        let entry = count(entry);
        let law = usize::try_from(reach.rule).ok().and_then(|at| laws.get(at));
        let known = law.is_some_and(|law| reach.variable < law.existentials);
        let key = (reach.rule, reach.variable);
        if !known || listed.insert(key, (entry, reach)).is_some() {
            return Err(Uncertain::Reach { entry }.into());
        }
    }
    for (rule, law) in (0_u32..).zip(laws) {
        for variable in 0..law.existentials {
            reader.meter.reserve(1)?;
            if !listed.contains_key(&(rule, variable)) {
                return Err(Uncertain::Unreached { rule, variable }.into());
            }
        }
    }
    Ok(listed)
}

/// The positions of one reach.
struct Sites<'a> {
    entry: u32,
    held: BTreeSet<&'a Position>,
    slots: BTreeMap<Slot, Vec<&'a Position>>,
}

impl<'a> Sites<'a> {
    /// Reads a reach, whose positions are different and each written by some
    /// head.
    fn read(
        reader: &mut Reader<'_>,
        written: &BTreeSet<&Position>,
        entry: u32,
        reach: &'a Reach,
    ) -> Result<Self, Refusal> {
        let number = reach.positions.len();
        let slots = map_bytes::<(Slot, Vec<&Position>)>(number);
        let listed = lists_bytes::<&Position>(number, number).saturating_add(slots);
        reader.hold(map_bytes::<&Position>(number).saturating_add(listed))?;
        let mut sites = Self {
            entry,
            held: BTreeSet::new(),
            slots: BTreeMap::new(),
        };
        for position in &reach.positions {
            let width = position.constants.len() as u64;
            reader.meter.reserve(width.saturating_add(1))?;
            if !written.contains(position) || !sites.held.insert(position) {
                return Err(Uncertain::Reach { entry }.into());
            }
            let slot = (position.sign, position.relation, position.slot);
            sites.slots.entry(slot).or_default().push(position);
        }
        Ok(sites)
    }

    /// Whether a witness of the reach can stand at every one of some
    /// positions at once.
    fn cover(&self, reader: &mut Reader<'_>, read: &[Position]) -> Result<bool, Refusal> {
        for position in read {
            let slot = (position.sign, position.relation, position.slot);
            let width = position.constants.len() as u64;
            let mut covered = false;
            reader.meter.reserve(1)?;
            for held in self.slots.get(&slot).into_iter().flatten() {
                reader.meter.reserve(width.saturating_add(1))?;
                covered = compatible(held, position);
                if covered {
                    break;
                }
            }
            if !covered {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Checks that the reach holds the positions at which a rule writes one
    /// of its witnesses.
    fn hold<'p>(
        &self,
        reader: &mut Reader<'_>,
        rule: u32,
        written: impl Iterator<Item = &'p Position>,
    ) -> Result<(), Refusal> {
        for position in written {
            reader.meter.reserve(1)?;
            if !self.held.contains(position) {
                let entry = self.entry;
                return Err(Uncertain::Escape { entry, rule }.into());
            }
        }
        Ok(())
    }
}
