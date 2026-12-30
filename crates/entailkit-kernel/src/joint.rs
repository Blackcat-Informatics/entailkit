// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of joint acyclicity, restricted or not, and of super-weak
//! acyclicity.
//!
//! The certificate states where the witnesses of each existential variable
//! can stand and an order of these variables. The check reads the
//! obligations of each such reach from every rule and looks up whether the
//! reach meets them. It extends no reach and looks for no cycle. The places
//! of a reach are positions, or the operands of head atoms for super-weak
//! acyclicity.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{bytes_of, gather_bytes, lists_bytes, map_bytes};
use entailkit_evidence::{Block, Position, Reach, Uncertain};
use entailkit_ir::{Rule, SignedAtom};

use crate::block::replayed;
use crate::termination::{Slot, compatible, places};
use crate::{Reader, Refusal, count};

/// A place that a variable stands at in an atom of a rule.
pub(crate) trait Place: Ord {
    /// The slot of the signed relation of the atom.
    fn slot(&self) -> Slot;

    /// The steps to look the place up.
    fn width(&self) -> u64;

    /// Whether some row can be written at this place of a head and read at
    /// a place of a body.
    fn feeds(&self, reader: &mut Reader<'_>, read: &Self) -> Result<bool, Refusal>;
}

impl Place for Position {
    fn slot(&self) -> Slot {
        (self.sign, self.relation, self.slot)
    }

    fn width(&self) -> u64 {
        self.constants.len() as u64
    }

    fn feeds(&self, reader: &mut Reader<'_>, read: &Self) -> Result<bool, Refusal> {
        reader.meter.reserve(read.width().saturating_add(1))?;
        Ok(compatible(self, read))
    }
}

/// What a certificate states of one existential variable.
pub(crate) struct Stated<'a, P> {
    pub(crate) rule: u32,
    pub(crate) variable: u32,
    pub(crate) rank: u32,
    pub(crate) places: &'a [P],
}

/// The places of a rule by variable.
struct Law<P> {
    universals: u32,
    existentials: u32,
    body: BTreeMap<u32, Vec<P>>,
    head: BTreeMap<u32, Vec<P>>,
}

/// The reach of each existential variable, by its rule and its ordinal,
/// with its entry in the certificate.
type Reaches<'s, 'a, P> = BTreeMap<(u32, u32), (u32, &'s Stated<'a, P>)>;

/// Checks the reaches of a certificate and the blocks they rest on.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    reaches: &[Reach],
    blocks: &[Block],
) -> Result<(), Refusal> {
    let blocked = replayed(reader, blocks)?;
    reader.hold(bytes_of::<Stated<'_, Position>>(reaches.len()))?;
    let stated = reaches.iter().map(|reach| Stated {
        rule: reach.rule,
        variable: reach.variable,
        rank: reach.rank,
        places: &reach.positions,
    });
    let stated: Vec<_> = stated.collect();
    let read = |reader: &mut Reader<'_>, _: u32, rule: &Rule, atoms: &[SignedAtom]| {
        places(reader, atoms, rule)
    };
    closed(reader, &stated, &blocked, read)
}

/// The rule and the ordinal of an existential variable, and the rule and the
/// universal variable that a block keeps its witnesses from.
type Blocked = BTreeSet<(u32, u32, u32, u32)>;

/// Checks that what a certificate states of each existential variable is
/// closed under every rule but where a block excuses it.
pub(crate) fn closed<'t, P: Place>(
    reader: &mut Reader<'t>,
    stated: &[Stated<'_, P>],
    blocked: &Blocked,
    places: impl Fn(&mut Reader<'t>, u32, &'t Rule, &'t [SignedAtom]) -> Result<Vec<(u32, P)>, Refusal>,
) -> Result<(), Refusal> {
    let laws = laws(reader, places)?;
    let listed = listed(reader, &laws, stated)?;
    let heads = laws.iter().flat_map(|law| law.head.values().flatten());
    reader.hold(gather_bytes::<&P>(heads.clone().count()))?;
    let written: BTreeSet<&P> = heads.collect();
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

/// Reads the places of every rule.
fn laws<'t, P: Place>(
    reader: &mut Reader<'t>,
    places: impl Fn(&mut Reader<'t>, u32, &'t Rule, &'t [SignedAtom]) -> Result<Vec<(u32, P)>, Refusal>,
) -> Result<Vec<Law<P>>, Refusal> {
    let theory = reader.theory;
    reader.hold(bytes_of::<Law<P>>(theory.rules().len()))?;
    let mut laws = Vec::with_capacity(theory.rules().len());
    for (number, rule) in (0_u32..).zip(theory.rules()) {
        reader.meter.reserve(1)?;
        let mut read = |atoms| -> Result<_, Refusal> {
            let mut held: BTreeMap<u32, Vec<P>> = BTreeMap::new();
            let places = places(reader, number, rule, atoms)?;
            let lists = map_bytes::<(u32, Vec<P>)>(places.len());
            let listed = lists_bytes::<P>(places.len(), places.len());
            reader.hold(lists.saturating_add(listed))?;
            for (variable, place) in places {
                held.entry(variable).or_default().push(place);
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
fn listed<'s, 'a, P>(
    reader: &mut Reader<'_>,
    laws: &[Law<P>],
    reaches: &'s [Stated<'a, P>],
) -> Result<Reaches<'s, 'a, P>, Refusal> {
    reader.hold(map_bytes::<((u32, u32), (u32, &Stated<'_, P>))>(
        reaches.len(),
    ))?;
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

/// The places of one reach.
struct Sites<'a, P> {
    entry: u32,
    held: BTreeSet<&'a P>,
    slots: BTreeMap<Slot, Vec<&'a P>>,
}

impl<'a, P: Place> Sites<'a, P> {
    /// Reads a reach, whose places are different and each written by some
    /// head.
    fn read(
        reader: &mut Reader<'_>,
        written: &BTreeSet<&P>,
        entry: u32,
        reach: &Stated<'a, P>,
    ) -> Result<Self, Refusal> {
        let number = reach.places.len();
        let slots = map_bytes::<(Slot, Vec<&P>)>(number);
        let listed = lists_bytes::<&P>(number, number).saturating_add(slots);
        reader.hold(map_bytes::<&P>(number).saturating_add(listed))?;
        let mut sites = Self {
            entry,
            held: BTreeSet::new(),
            slots: BTreeMap::new(),
        };
        for place in reach.places {
            reader.meter.reserve(place.width().saturating_add(1))?;
            if !written.contains(place) || !sites.held.insert(place) {
                return Err(Uncertain::Reach { entry }.into());
            }
            sites.slots.entry(place.slot()).or_default().push(place);
        }
        Ok(sites)
    }

    /// Whether a witness of the reach can stand at every one of some
    /// places at once.
    fn cover(&self, reader: &mut Reader<'_>, read: &[P]) -> Result<bool, Refusal> {
        for place in read {
            let mut covered = false;
            reader.meter.reserve(1)?;
            for held in self.slots.get(&place.slot()).into_iter().flatten() {
                covered = held.feeds(reader, place)?;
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

    /// Checks that the reach holds the places at which a rule writes one
    /// of its witnesses.
    fn hold<'p>(
        &self,
        reader: &mut Reader<'_>,
        rule: u32,
        written: impl Iterator<Item = &'p P>,
    ) -> Result<(), Refusal>
    where
        P: 'p,
    {
        for place in written {
            reader.meter.reserve(1)?;
            if !self.held.contains(place) {
                let entry = self.entry;
                return Err(Uncertain::Escape { entry, rule }.into());
            }
        }
        Ok(())
    }
}
