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

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_datalog::Halt;
use entailkit_evidence::{Argument, Block, Meter, Mismatch, Position, Reach, Unsupported};
use entailkit_ir::{PreparedTheory, Rule};

use crate::acyclicity::{Slot, compatible, content, places};
use crate::blocks::{self, Firing};
use crate::cycles::Steps;

/// A variable that a body and its head share, with its positions in each.
#[derive(Default)]
struct Shared {
    read: Vec<Position>,
    written: Vec<Position>,
}

/// The positions of a rule.
struct Law<'a> {
    position: u32,
    rule: &'a Rule,
    /// The shared variables in order.
    shared: BTreeMap<u32, Shared>,
    /// The positions of each existential variable in order.
    created: Vec<Vec<Position>>,
}

/// The rules with the shared variables that read each slot.
struct Analysis<'a> {
    theory: &'a PreparedTheory,
    laws: Vec<Law<'a>>,
    readers: BTreeMap<Slot, BTreeSet<(usize, u32)>>,
}

/// The positions of a reach by slot.
type Sites = BTreeMap<Slot, BTreeSet<Position>>;

/// The reach of one existential variable, with the rules that create a
/// witness for one of its witnesses.
struct Reached {
    sites: Sites,
    needed: Vec<usize>,
}

const fn slot(position: &Position) -> Slot {
    (position.sign, position.relation, position.slot)
}

/// Argues that the rules are jointly acyclic, or that they are once the
/// firings that never happen are left out.
pub(crate) fn argue(theory: &PreparedTheory, meter: &mut dyn Meter) -> Result<Argument, Halt> {
    let analysis = Analysis::read(theory, meter)?;
    if let Ok(reaches) = analysis.reaches(None, meter)? {
        return Ok(Argument::Joint(reaches.into()));
    }
    let mut blocks = Vec::new();
    match analysis.reaches(Some(&mut blocks), meter)? {
        Ok(reaches) => Ok(Argument::Restricted {
            reaches: reaches.into(),
            blocks: blocks.into(),
        }),
        Err(rule) => Err(Unsupported::Uncertified { rule }.into()),
    }
}

impl<'a> Analysis<'a> {
    fn read(theory: &'a PreparedTheory, meter: &mut dyn Meter) -> Result<Self, Halt> {
        let mut laws = Vec::with_capacity(theory.rules().len());
        let mut readers: BTreeMap<Slot, BTreeSet<_>> = BTreeMap::new();
        for (number, rule) in theory.rules().iter().enumerate() {
            meter.reserve(1)?;
            let mut shared: BTreeMap<u32, Shared> = BTreeMap::new();
            for (variable, position) in places(theory, rule, &rule.head, meter)? {
                shared.entry(variable).or_default().written.push(position);
            }
            let mut created = shared.split_off(&rule.universals());
            for (variable, position) in places(theory, rule, &rule.body, meter)? {
                if let Some(shared) = shared.get_mut(&variable) {
                    let reader = readers.entry(slot(&position)).or_default();
                    reader.insert((number, variable));
                    shared.read.push(position);
                }
            }
            let variables = rule.universals()..rule.universals().saturating_add(rule.existentials);
            let created = variables.map(|variable| {
                let held = created.remove(&variable);
                held.map_or_default(|held| held.written)
            });
            laws.push(Law {
                position: u32::try_from(number)
                    .map_err(|_overflow| Halt::Failed(Mismatch::Length))?,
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
    fn reaches(
        &self,
        mut blocks: Option<&mut Vec<Block>>,
        meter: &mut dyn Meter,
    ) -> Result<Result<Vec<Reach>, u32>, Halt> {
        let mut steps = Steps::default();
        let nodes = self.laws.iter().map(|law| {
            let nodes = law.created.iter().map(|_| steps.node());
            nodes.collect()
        });
        let nodes: Vec<Vec<usize>> = nodes.collect();
        let mut found = Vec::new();
        for (law, own) in self.laws.iter().zip(&nodes) {
            for (variable, &node) in (0_u32..).zip(own) {
                let reached = self.reach(law, variable, blocks.as_deref_mut(), meter)?;
                for &needed in &reached.needed {
                    let rule = self.laws.get(needed).map(|law| law.position);
                    for &target in nodes.get(needed).into_iter().flatten() {
                        steps.link(node, (target, rule), meter)?;
                    }
                }
                found.push((law.position, variable, reached.sites));
            }
        }
        let ranks = match steps.ranks(meter)? {
            Ok(ranks) => ranks,
            Err(rule) => return Ok(Err(rule)),
        };
        let mut reaches = Vec::with_capacity(found.len());
        for ((rule, variable, sites), rank) in found.into_iter().zip(ranks) {
            let mut positions = Vec::new();
            for position in sites.into_values().flatten() {
                positions.push((content(self.theory, &position)?, position));
            }
            positions.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
            reaches.push(Reach {
                rule,
                variable,
                positions: positions
                    .into_iter()
                    .map(|(_, position)| position)
                    .collect(),
                rank,
            });
        }
        Ok(Ok(reaches))
    }

    /// Follows the witnesses of one existential variable.
    fn reach(
        &self,
        creator: &Law<'_>,
        witness: u32,
        mut blocks: Option<&mut Vec<Block>>,
        meter: &mut dyn Meter,
    ) -> Result<Reached, Halt> {
        let mut reached = Reached {
            sites: Sites::new(),
            needed: Vec::new(),
        };
        let place = usize::try_from(witness).ok();
        let created = place.and_then(|place| creator.created.get(place));
        let mut open: Vec<&Position> = created.into_iter().flatten().collect();
        let mut followed = BTreeSet::new();
        while let Some(position) = open.pop() {
            meter.reserve(1)?;
            let sites = reached.sites.entry(slot(position)).or_default();
            if !sites.insert(position.clone()) {
                continue;
            }
            for &(number, variable) in self.readers.get(&slot(position)).into_iter().flatten() {
                meter.reserve(1)?;
                let law = self.laws.get(number);
                let shared = law.and_then(|law| Some((law, law.shared.get(&variable)?)));
                let Some((law, shared)) = shared else {
                    continue;
                };
                let reader = (number, variable);
                if followed.contains(&reader) || !covers(&reached.sites, &shared.read, meter)? {
                    continue;
                }
                followed.insert(reader);
                if !law.created.is_empty() {
                    if let Some(blocks) = blocks.as_deref_mut() {
                        let firing = Firing {
                            creator: (creator.position, creator.rule),
                            witness,
                            rule: (law.position, law.rule),
                            variable,
                        };
                        if let Some(block) = blocks::search(self.theory, firing, meter)? {
                            blocks.push(block);
                            continue;
                        }
                    }
                    reached.needed.push(number);
                }
                open.extend(&shared.written);
            }
        }
        Ok(reached)
    }
}

/// Whether each of some positions is compatible with one of the sites.
fn covers(sites: &Sites, read: &[Position], meter: &mut dyn Meter) -> Result<bool, Halt> {
    for position in read {
        let held = sites.get(&slot(position));
        let mut found = false;
        for site in held.into_iter().flatten() {
            meter.reserve(1_u64.saturating_add(site.constants.len() as u64))?;
            if compatible(site, position) {
                found = true;
                break;
            }
        }
        if !found {
            return Ok(false);
        }
    }
    Ok(true)
}
