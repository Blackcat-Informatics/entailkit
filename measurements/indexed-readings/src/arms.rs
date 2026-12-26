// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The arms: how each one reads the marks of an atom in a reading from
//! the engine, and what the reading costs.

use std::collections::{BTreeMap, BTreeSet};

use entailkit::{Charge, Information, Spend as Charges};

use crate::formula::Marks;
use crate::source::{Mark, Theory};
use crate::stated::{Bench, Layout, Probe, Ran};

/// What an arm found for one probe.
#[derive(Debug, Clone, Default)]
pub(crate) struct Found {
    /// The two marks, or none when an attempt stopped. A glut probe
    /// states its answer as the mark of support.
    pub(crate) marks: Option<Marks>,
    /// The source of each claim that a derivation of a mark uses.
    pub(crate) depends: BTreeSet<String>,
}

/// The work of an arm on one theory.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spend {
    /// The steps of every attempt.
    pub(crate) steps: u64,
    /// The steps of every attempt by what they paid for.
    pub(crate) charges: Charges,
    /// The entries of the evidence that every attempt delivered.
    pub(crate) entries: u64,
    /// The attempts.
    pub(crate) requests: u64,
    /// The theories prepared.
    pub(crate) prepares: u64,
    /// The steps of the resumes that a run asks for to split its work.
    /// They are charged to no ceiling.
    pub(crate) again: u64,
    /// Whether each completed attempt is resumed once.
    split: bool,
    /// The steps left under the one ceiling of the theory.
    left: u64,
    /// Whether an attempt stopped or found no step left.
    pub(crate) stopped: bool,
}

impl Spend {
    /// Nothing spent under a ceiling.
    pub(crate) fn new(ceiling: u64, split: bool) -> Self {
        Self {
            steps: 0,
            charges: Charges::default(),
            entries: 0,
            requests: 0,
            prepares: 0,
            again: 0,
            split,
            left: ceiling,
            stopped: false,
        }
    }

    /// Makes one attempt under what is left, or none when nothing is.
    fn attempt(
        &mut self,
        bench: &Bench,
        probe: &Probe,
        mark: Option<Mark>,
        withdrawn: Option<&str>,
    ) -> Result<Option<Ran>, String> {
        if self.left == 0 {
            self.stopped = true;
            return Ok(None);
        }
        let ran = bench.run(probe, mark, withdrawn, self.left, self.split)?;
        self.requests += 1;
        self.steps += ran.steps;
        for charge in Charge::ALL {
            self.charges.add(charge, ran.charges.of(charge));
        }
        self.entries += ran.entries;
        self.again += ran.again;
        self.left = self.left.saturating_sub(ran.steps);
        if ran.information.is_none() {
            self.stopped = true;
            return Ok(None);
        }
        Ok(Some(ran))
    }
}

/// The marks that a checked answer about a signed atom states.
fn signed(information: Information) -> Result<Marks, String> {
    match information {
        Information::Supported => Ok((true, false)),
        Information::Opposed => Ok((false, true)),
        Information::Both => Ok((true, true)),
        Information::Neither => Ok((false, false)),
        other => Err(format!("an attempt that ran to its end reports {other:?}")),
    }
}

/// Whether a checked answer about an atom that nothing opposes supports
/// it.
fn positive(information: Information) -> Result<bool, String> {
    match information {
        Information::Supported => Ok(true),
        Information::Neither => Ok(false),
        other => Err(format!("an atom that no literal opposes is {other:?}")),
    }
}

/// Reads one probe from a bench.
fn read(
    spend: &mut Spend,
    bench: &Bench,
    layout: Layout,
    probe: &Probe,
    withdrawn: Option<&str>,
) -> Result<Found, String> {
    let mut found = Found::default();
    if layout == Layout::Encoded && matches!(probe, Probe::Marks(..)) {
        let mut marks = [false; 2];
        for (slot, mark) in marks.iter_mut().zip([Mark::Support, Mark::Opposition]) {
            let Some(ran) = spend.attempt(bench, probe, Some(mark), withdrawn)? else {
                return Ok(Found::default());
            };
            *slot = positive(ran.information.ok_or("no answer")?)?;
            found.depends.extend(ran.depends);
        }
        found.marks = Some((marks[0], marks[1]));
        return Ok(found);
    }
    let Some(ran) = spend.attempt(bench, probe, None, withdrawn)? else {
        return Ok(found);
    };
    let information = ran.information.ok_or("no answer")?;
    found.marks = Some(match probe {
        Probe::Marks(..) => signed(information)?,
        Probe::Glut(_) => (positive(information)?, false),
    });
    found.depends = ran.depends;
    Ok(found)
}

/// An arm that reads probes.
pub(crate) trait Arm {
    /// Reads a probe, before or after the withdrawal.
    fn probe(&mut self, probe: &Probe, after: bool) -> Result<Found, String>;
    /// The work so far.
    fn spend(&self) -> Spend;
}

/// An arm that states the whole theory once.
#[derive(Debug)]
pub(crate) struct Whole<'theory> {
    theory: &'theory Theory,
    layout: Layout,
    bench: Bench,
    known: BTreeMap<(Probe, bool), Found>,
    spend: Spend,
}

impl<'theory> Whole<'theory> {
    /// Prepares the theory in the layout.
    pub(crate) fn new(
        theory: &'theory Theory,
        layout: Layout,
        probes: &BTreeSet<Probe>,
        mut spend: Spend,
    ) -> Result<Self, String> {
        spend.prepares = 1;
        Ok(Self {
            theory,
            layout,
            bench: Bench::new(theory, layout, probes, &[])?,
            known: BTreeMap::new(),
            spend,
        })
    }
}

impl Arm for Whole<'_> {
    fn probe(&mut self, probe: &Probe, after: bool) -> Result<Found, String> {
        let key = (probe.clone(), after);
        if let Some(found) = self.known.get(&key) {
            return Ok(found.clone());
        }
        let withdrawn = self.theory.withdraw.as_deref().filter(|_| after);
        let found = read(&mut self.spend, &self.bench, self.layout, probe, withdrawn)?;
        self.known.insert(key, found.clone());
        Ok(found)
    }

    fn spend(&self) -> Spend {
        self.spend
    }
}

/// One state of the separate arm: what the bridges carried and what is
/// known under it.
#[derive(Debug, Default)]
struct Apart {
    /// What each bridge carried, with the sources it rests on.
    carried: BTreeMap<(usize, Mark), BTreeSet<String>>,
    known: BTreeMap<Probe, Found>,
    settled: bool,
}

/// The arm that states each reading alone and carries each bridge by
/// asking its origin and stating the answer in its target.
#[derive(Debug)]
pub(crate) struct Separate<'theory> {
    theory: &'theory Theory,
    probes: BTreeSet<Probe>,
    /// The readings that a requested judgment can depend on.
    needed: BTreeSet<usize>,
    /// Each reading prepared with what was carried into it. A withdrawal
    /// is a selection of sources, so one prepared reading serves both
    /// states while the same claims are carried into it.
    benches: BTreeMap<(usize, Vec<(usize, Mark)>), Bench>,
    states: [Apart; 2],
    spend: Spend,
}

impl<'theory> Separate<'theory> {
    /// Fixes the readings to state. Nothing is prepared yet.
    pub(crate) fn new(theory: &'theory Theory, probes: &BTreeSet<Probe>, spend: Spend) -> Self {
        let mut needed: BTreeSet<usize> = probes.iter().map(Probe::reading).collect();
        loop {
            let more: Vec<usize> = theory
                .bridges
                .iter()
                .filter(|bridge| needed.contains(&bridge.to) && !needed.contains(&bridge.from))
                .map(|bridge| bridge.from)
                .collect();
            if more.is_empty() {
                break;
            }
            needed.extend(more);
        }
        // The origin of a bridge is asked for the atom the bridge carries.
        let mut probes = probes.clone();
        for bridge in &theory.bridges {
            if needed.contains(&bridge.to) {
                probes.insert(Probe::Marks(bridge.from, bridge.atom.clone()));
            }
        }
        Self {
            theory,
            probes,
            needed,
            benches: BTreeMap::new(),
            states: [Apart::default(), Apart::default()],
            spend,
        }
    }

    /// Reads a probe from the theory of its reading alone, prepared with
    /// what the bridges have carried into it so far.
    fn local(&mut self, probe: &Probe, after: bool) -> Result<Found, String> {
        let theory = self.theory;
        let state = self
            .states
            .get_mut(usize::from(after))
            .ok_or("no such state")?;
        if let Some(found) = state.known.get(probe) {
            return Ok(found.clone());
        }
        let reading = probe.reading();
        let carried: Vec<(usize, Mark)> = state
            .carried
            .keys()
            .filter(|(bridge, _)| {
                theory.bridges.get(*bridge).map(|bridge| bridge.to) == Some(reading)
            })
            .copied()
            .collect();
        let key = (reading, carried);
        if !self.benches.contains_key(&key) {
            let layout = Layout::Separate(reading);
            let bench = Bench::new(theory, layout, &self.probes, &key.1)?;
            self.spend.prepares += 1;
            self.benches.insert(key.clone(), bench);
        }
        let bench = self.benches.get(&key).ok_or("no bench")?;
        let withdrawn = theory.withdraw.as_deref().filter(|_| after);
        let layout = Layout::Separate(reading);
        let mut found = read(&mut self.spend, bench, layout, probe, withdrawn)?;
        // A derivation that uses a carried claim rests on what the answer
        // at the origin rested on.
        let mut through = BTreeSet::new();
        for source in &found.depends {
            let mut fields = source.split('\t');
            if fields.next() != Some("bridge") {
                continue;
            }
            let (name, sign) = (fields.next(), fields.next());
            let bridge = theory
                .bridges
                .iter()
                .position(|bridge| Some(bridge.name.as_str()) == name);
            let mark = [Mark::Support, Mark::Opposition]
                .into_iter()
                .find(|mark| Some(mark.sign().to_string().as_str()) == sign);
            let (Some(bridge), Some(mark)) = (bridge, mark) else {
                return Err(format!("`{source}` names no carried claim"));
            };
            let origin = state.carried.get(&(bridge, mark));
            through.extend(
                origin
                    .ok_or("a claim that no bridge carried")?
                    .iter()
                    .cloned(),
            );
        }
        found.depends.extend(through);
        if found.marks.is_some() {
            state.known.insert(probe.clone(), found.clone());
        }
        Ok(found)
    }

    /// Carries the bridges until none carries anything new. Returns
    /// whether every origin was read to its end.
    fn settle(&mut self, after: bool) -> Result<bool, String> {
        let theory = self.theory;
        loop {
            let mut grew = false;
            for (position, bridge) in theory.bridges.iter().enumerate() {
                if !self.needed.contains(&bridge.to) {
                    continue;
                }
                let probe = Probe::Marks(bridge.from, bridge.atom.clone());
                let found = self.local(&probe, after)?;
                let Some(marks) = found.marks else {
                    return Ok(false);
                };
                let state = self
                    .states
                    .get_mut(usize::from(after))
                    .ok_or("no such state")?;
                for &mark in &bridge.marks {
                    let held = match mark {
                        Mark::Support => marks.0,
                        Mark::Opposition => marks.1,
                    };
                    if held && !state.carried.contains_key(&(position, mark)) {
                        state
                            .carried
                            .insert((position, mark), found.depends.clone());
                        // The target is stated again with the new claim.
                        state.known.retain(|known, _| known.reading() != bridge.to);
                        grew = true;
                    }
                }
            }
            if !grew {
                return Ok(true);
            }
        }
    }
}

impl Arm for Separate<'_> {
    fn probe(&mut self, probe: &Probe, after: bool) -> Result<Found, String> {
        let settled = self
            .states
            .get(usize::from(after))
            .is_some_and(|state| state.settled);
        if !settled {
            if !self.settle(after)? {
                return Ok(Found::default());
            }
            if let Some(state) = self.states.get_mut(usize::from(after)) {
                state.settled = true;
            }
        }
        self.local(probe, after)
    }

    fn spend(&self) -> Spend {
        self.spend
    }
}
