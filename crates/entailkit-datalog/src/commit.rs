// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The facts one step adds to one relation.
//!
//! A step collects candidate rows for a relation, sorts them and stores
//! those the relation does not hold as one run. The rows of that run are
//! numbered as facts in row order. Every function here reads the state
//! and changes nothing: the caller installs what it returns once the
//! whole step is paid for. What a function returns is held as memory when it
//! returns.
//!
//! One row can have several candidates. The candidate kept is the least:
//! by the order of the rules, then by the place of the literal that reads
//! the newest facts, then by the rows the body literals read, compared in
//! body order.

use alloc::vec::Vec;

use entailkit_core::{Account, Digest, Quantity, Scratch, bytes_of};
use entailkit_evidence::{Mismatch, Stop};
use entailkit_ir::PreparedTheory;
use entailkit_relations::{Batch, Key, Probe, Push, Records, Run, Slot, Solutions, Tiers, merged};

use crate::Halt;
use crate::program::Plan;
use crate::state::{Dictionary, Entry, Materialization, Origin};

/// One application of a rule in a commit: the rule, the pattern of its
/// head by ids and the ways its body holds.
pub(crate) struct Part<'a> {
    pub(crate) plan: &'a Plan,
    pub(crate) head: &'a [Slot<u32>],
    pub(crate) solutions: Solutions,
}

/// The content identity of the value with an id.
pub(crate) fn identity(
    theory: &PreparedTheory,
    dictionary: &Dictionary,
    id: u32,
) -> Result<Digest, Halt> {
    if let Some(term) = dictionary.constant(id) {
        return Ok(theory.terms().digest(term)?);
    }
    // The list of identities holds the triple terms beside the witnesses.
    #[cfg(feature = "construction-exercise")]
    let place = id.checked_sub(u32::try_from(dictionary.constants.len()).unwrap_or(u32::MAX));
    #[cfg(not(feature = "construction-exercise"))]
    let place = dictionary.witness(id);
    let place = place.and_then(|place| usize::try_from(place).ok());
    let identity = place.and_then(|place| dictionary.witnesses.get(place));
    identity.copied().ok_or(Halt::Failed(Mismatch::Foreign))
}

/// How the runs of a relation take the run of a commit.
pub(crate) enum Taken {
    /// The run becomes the newest run.
    Pushed(Push),
    /// One run replaces every run.
    Replaced(Run),
    /// The runs stay as they are.
    Kept,
}

impl Taken {
    /// Applies the change to the runs it was planned on.
    pub(crate) fn install<A: Account + ?Sized>(self, tiers: &mut Tiers, account: &mut A) {
        match self {
            Self::Pushed(push) => tiers.install(push, account),
            Self::Replaced(run) => tiers.replace(run, account),
            Self::Kept => {}
        }
    }
}

/// The runs of a relation that have rows, in a list with room for one more.
pub(crate) fn runs<'a, A: Account + ?Sized>(
    tiers: &'a Tiers,
    scratch: &mut Scratch,
    account: &mut A,
) -> Result<Vec<&'a Run>, A::Stop> {
    let most = tiers.settled().len().saturating_add(2);
    scratch.hold(bytes_of::<&Run>(most), account)?;
    let mut runs = Vec::with_capacity(most);
    runs.extend(tiers.runs());
    Ok(runs)
}

/// Plans how the runs of a relation take the run of a commit.
///
/// While the stratum grows, the run is pushed and becomes the newest run.
/// At the last commit of the stratum the runs of the relation become one
/// run, which later strata and the proposals read in one pass.
pub(crate) fn take<A: Account + ?Sized>(
    tiers: &Tiers,
    run: Run,
    grows: bool,
    account: &mut A,
) -> Result<Taken, A::Stop> {
    if grows {
        return Ok(Taken::Pushed(tiers.push(run, account)?));
    }
    let held = tiers.runs().count();
    if run.is_empty() && held < 2 {
        return Ok(Taken::Kept);
    }
    if held == 0 {
        return Ok(Taken::Replaced(run));
    }
    let mut scratch = Scratch::default();
    let mut runs = runs(tiers, &mut scratch, account)?;
    runs.push(&run);
    let whole = merged(&runs, &mut |_| true, account)?;
    account.release(Quantity::Memory, run.memory());
    scratch.end(account);
    Ok(Taken::Replaced(whole))
}

/// The stated facts a batch adds to one relation: the run of the rows in
/// `appeared` that the relation does not hold, numbered from `first` on,
/// and the fact of each in that order.
///
/// The step spends one step for each term it gives an id, the work of the
/// sort and of the run, and two steps for each fact.
pub(crate) fn stated<A>(
    state: &Materialization,
    node: usize,
    batch: &Batch,
    appeared: &[Key],
    first: u64,
    account: &mut A,
) -> Result<(Run, Vec<Entry>), Halt>
where
    A: Account<Stop = Stop> + ?Sized,
{
    let fault = Halt::Failed(Mismatch::Foreign);
    let extent = state.extents.get(node).ok_or(fault)?;
    let row = |key: &Key| batch.get(key).map(|(row, _)| row);
    let Some(arity) = appeared.first().and_then(row).map(<[_]>::len) else {
        return Ok((Run::default(), Vec::new()));
    };
    let mut scratch = Scratch::default();
    scratch.hold(bytes_of::<u32>(arity), account)?;
    let mut records = Records::new(arity);
    let mut ids = Vec::with_capacity(arity);
    for key in appeared {
        let row = row(key).filter(|row| row.len() == arity).ok_or(fault)?;
        account.spend(arity as u64)?;
        ids.clear();
        for &term in row {
            ids.push(state.dictionary.id(term).ok_or(fault)?);
        }
        records.push(&ids, account)?;
    }
    let held = runs(&extent.rows, &mut scratch, account)?;
    let sorted = records.sort(account)?;
    let (run, kept) = sorted.run(&held, first, &mut earliest(fault), account)?;
    account.release(Quantity::Memory, sorted.memory());
    drop(sorted);
    account.spend(2 * kept.len() as u64)?;
    let mut entries = room(kept.len(), account)?;
    let keys = bytes_of::<Digest>(arity).saturating_mul(kept.len() as u64);
    account.hold(Quantity::Memory, keys)?;
    let listed = bytes_of::<u64>(kept.capacity());
    for number in kept {
        let place = usize::try_from(number).ok();
        let key = place.and_then(|at| appeared.get(at)).ok_or(fault)?;
        entries.push(Entry {
            node,
            key: key.clone(),
            origin: Origin::Stated,
        });
    }
    account.release(Quantity::Memory, listed);
    scratch.end(account);
    Ok((run, entries))
}

/// Keeps the first candidate of each new row, and holds the fact before its
/// row is written.
pub(crate) fn earliest<A>(fault: Halt) -> impl FnMut(&[u64], &mut A) -> Result<u64, Halt>
where
    A: Account<Stop = Stop> + ?Sized,
{
    move |group, account| {
        account.hold(Quantity::Facts, 1)?;
        group.first().copied().ok_or(fault)
    }
}

/// A list with room for some facts. The memory of the list is held.
pub(crate) fn room<A: Account + ?Sized>(
    facts: usize,
    account: &mut A,
) -> Result<Vec<Entry>, A::Stop> {
    account.hold(Quantity::Memory, bytes_of::<Entry>(facts))?;
    Ok(Vec::with_capacity(facts))
}

/// The facts one commit adds to one relation: the run of the rows its
/// rules conclude that the relation does not hold, numbered from `first`
/// on, and the fact of each in that order.
///
/// The applications are those of the commit in order. Each adds the head
/// of each of its solutions as a candidate.
pub(crate) fn concluded<A>(
    theory: &PreparedTheory,
    state: &Materialization,
    node: usize,
    parts: &[Part<'_>],
    first: u64,
    account: &mut A,
) -> Result<(Run, Vec<Entry>), Halt>
where
    A: Account<Stop = Stop> + ?Sized,
{
    let fault = Halt::Failed(Mismatch::Length);
    let about = parts.iter().filter(|part| part.plan.head == node);
    let Some(arity) = about.clone().next().map(|part| part.head.len()) else {
        return Ok((Run::default(), Vec::new()));
    };
    let mut scratch = Scratch::default();
    let count = about.clone().count();
    let widest = about.clone().map(|part| part.plan.rest.len()).max();
    scratch.hold(bytes_of::<(&Part<'_>, u64, Probe<'_>)>(count), account)?;
    // The values of a candidate and those of the least one so far.
    scratch.hold(bytes_of::<[u32; 2]>(widest.unwrap_or(0)), account)?;
    let mut parts: Vec<&Part<'_>> = Vec::with_capacity(count);
    parts.extend(about);
    let extent = state.extents.get(node).ok_or(fault)?;
    let mut records = Records::new(arity);
    let mut ends = Vec::with_capacity(parts.len());
    for part in &parts {
        let end = records.len().saturating_add(part.solutions.len() as u64);
        records.extend(&part.solutions, part.head, account)?;
        if records.len() != end {
            return Err(fault);
        }
        ends.push(end);
    }
    let mut probes = Vec::with_capacity(count);
    for part in &parts {
        probes.push(part.solutions.probe(account)?);
    }
    let mut candidates = Candidates {
        parts,
        ends,
        probes,
    };
    let held = runs(&extent.rows, &mut scratch, account)?;
    let sorted = records.sort(account)?;
    let mut least = |group: &[u64], account: &mut A| {
        account.hold(Quantity::Facts, 1)?;
        candidates.least(group, account)
    };
    let (run, kept) = sorted.run(&held, first, &mut least, account)?;
    account.release(Quantity::Memory, sorted.memory());
    drop(sorted);
    let mut entries = room(kept.len(), account)?;
    let listed = bytes_of::<u64>(kept.capacity());
    let mut kept = kept.into_iter();
    let mut record = |row: &[u32], _: u64, account: &mut A| -> Result<(), Halt> {
        let number = kept.next().ok_or(fault)?;
        entries.push(candidates.entry(theory, state, row, number, account)?);
        Ok(())
    };
    run.each(&mut record, account)?;
    account.release(Quantity::Memory, listed);
    scratch.end(account);
    Ok((run, entries))
}

/// The candidates of one relation in one commit.
struct Candidates<'a> {
    /// The applications that conclude the relation, in order.
    parts: Vec<&'a Part<'a>>,
    /// The number after the last candidate of each application.
    ends: Vec<u64>,
    /// A reader of the solutions of each application.
    probes: Vec<Probe<'a>>,
}

impl Candidates<'_> {
    /// The application a candidate comes from and the place of its
    /// solution there.
    fn place(&self, number: u64) -> Option<(usize, u64)> {
        let part = self.ends.partition_point(|&end| end <= number);
        let start = match part.checked_sub(1) {
            Some(before) => self.ends.get(before).copied()?,
            None => 0,
        };
        Some((part, number.checked_sub(start)?))
    }

    /// The candidate one row keeps, from the ascending numbers of its
    /// candidates.
    ///
    /// The candidates of the first application that concludes the row
    /// come first. Two candidates of one row agree on every variable of
    /// the head, so they are compared by the other variables in the order
    /// the body first names them, which is the order of the rows the body
    /// literals read. Solutions that are in the order of their rows need
    /// no comparison: the first candidate is the least.
    fn least<A>(&mut self, group: &[u64], account: &mut A) -> Result<u64, Halt>
    where
        A: Account<Stop = Stop> + ?Sized,
    {
        let fault = Halt::Failed(Mismatch::Length);
        let &first = group.first().ok_or(fault)?;
        let (part, offset) = self.place(first).ok_or(fault)?;
        let end = self.ends.get(part).copied().ok_or(fault)?;
        let held = self.parts.get(part).ok_or(fault)?;
        let rivals = group.iter().take_while(|&&number| number < end).count();
        if rivals < 2 || held.solutions.ordered() {
            return Ok(first);
        }
        let probe = self.probes.get_mut(part).ok_or(fault)?;
        let start = first.saturating_sub(offset);
        let mut least: Option<(Vec<u32>, u64)> = None;
        for &number in group.iter().take(rivals) {
            let mut values = Vec::with_capacity(held.plan.rest.len());
            for &variable in &held.plan.rest {
                let value = probe.value(variable, number.saturating_sub(start), account)?;
                values.push(value.ok_or(fault)?);
            }
            if least.as_ref().is_none_or(|(best, _)| values < *best) {
                least = Some((values, number));
            }
        }
        least.map(|(_, number)| number).ok_or(fault)
    }

    /// The fact of a new row that keeps a candidate.
    ///
    /// The fact spends four steps for its parts, one for each variable it
    /// gives a value and one for each digest of its key, besides the reads
    /// of the solution for the variables the row does not hold and for
    /// the facts the body literals read.
    fn entry<A>(
        &mut self,
        theory: &PreparedTheory,
        state: &Materialization,
        row: &[u32],
        number: u64,
        account: &mut A,
    ) -> Result<Entry, Halt>
    where
        A: Account<Stop = Stop> + ?Sized,
    {
        let fault = Halt::Failed(Mismatch::Length);
        let (part, at) = self.place(number).ok_or(fault)?;
        let plan = self.parts.get(part).ok_or(fault)?.plan;
        let probe = self.probes.get_mut(part).ok_or(fault)?;
        let parts = (plan.width as u64).saturating_add(row.len() as u64);
        account.spend(parts.saturating_add(4))?;
        let boxed = bytes_of::<u32>(plan.width)
            + bytes_of::<usize>(plan.body.len())
            + bytes_of::<Digest>(plan.pattern.len());
        account.hold(Quantity::Memory, boxed)?;
        let mut substitution = Vec::with_capacity(plan.width);
        for (variable, position) in (0_u32..).zip(&plan.held) {
            let id = match position.and_then(|position| row.get(position)) {
                Some(&id) => id,
                None => probe.value(variable, at, account)?.ok_or(fault)?,
            };
            substitution.push(id);
        }
        let mut premises = Vec::with_capacity(plan.body.len());
        for literal in 0..plan.body.len() {
            let fact = probe.fact(literal, at, account)?;
            let fact = fact.and_then(|fact| usize::try_from(fact).ok());
            premises.push(fact.ok_or(fault)?);
        }
        let mut key = Vec::with_capacity(plan.pattern.len());
        for slot in &plan.pattern {
            key.push(match *slot {
                Slot::Constant(term) => theory.terms().digest(term)?,
                Slot::Variable(variable) => {
                    let place = usize::try_from(variable).ok();
                    let id = place.and_then(|at| substitution.get(at)).copied();
                    identity(theory, &state.dictionary, id.ok_or(fault)?)?
                }
            });
        }
        Ok(Entry {
            node: plan.head,
            key: key.into(),
            origin: Origin::Rule {
                rule: plan.rule,
                substitution: substitution.into(),
                premises: premises.into(),
            },
        })
    }
}
