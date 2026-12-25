// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The baselines built from the ordered form, and the ordering pass.

use entailkit::Step;

use crate::random::Random;

/// The seed of the permutation of the unordered form.
const SEED: u64 = 0xbb67_ae85_84ca_a73b;

/// Why the ordering pass or the unfolding refuses an array of steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Disorder {
    /// A premise names a position outside the array.
    Outside,
    /// A premise leads back to a step that rests on it.
    Cycle,
    /// A premise names its own step or a later one.
    Later,
}

/// The tree of a derivation.
#[derive(Debug)]
pub(crate) enum Tree {
    /// The steps, each premise before the step that uses it.
    Built(Vec<Step>),
    /// The steps the tree would have, which are above the ceiling.
    Stopped(u64),
}

impl Tree {
    /// The steps of the tree, whether or not it is built.
    pub(crate) fn steps(&self) -> u64 {
        match self {
            Self::Built(steps) => steps.len() as u64,
            Self::Stopped(steps) => *steps,
        }
    }
}

/// The work of one ordering pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Ordering {
    /// The steps marked.
    pub(crate) marked: u64,
    /// The premises read.
    pub(crate) read: u64,
    /// The steps written.
    pub(crate) written: u64,
    /// The changes of a mark: one that opens a step and one that ends it.
    pub(crate) marks: u64,
    /// The searches of a structure. The pass reaches each step and each
    /// mark by its position, so no part of it raises this count.
    pub(crate) searches: u64,
}

impl Ordering {
    /// The steps of the pass.
    pub(crate) const fn steps(self) -> u64 {
        self.marked + self.read + self.written
    }
}

/// What the ordering pass knows of a step.
#[derive(Debug, Clone, Copy)]
enum Mark {
    Untouched,
    Open,
    /// The step is written at this position.
    Done(u32),
}

/// The premises of a step.
pub(crate) fn premises(step: &Step) -> &[u32] {
    match step {
        Step::Claim(_) => &[],
        Step::Rule { premises, .. } => premises,
    }
}

/// A step with other premises.
pub(crate) fn rebased(step: &Step, premises: Vec<u32>) -> Step {
    match step {
        Step::Claim(claim) => Step::Claim(*claim),
        Step::Rule {
            rule, substitution, ..
        } => Step::Rule {
            rule: *rule,
            substitution: substitution.clone(),
            premises: premises.into(),
        },
    }
}

/// The bytes of a certificate: one for the kind of a step and four for
/// each number. A nested form leaves out the premises.
pub(crate) fn bytes(steps: &[Step], nested: bool) -> u64 {
    let numbers: usize = steps
        .iter()
        .map(|step| match step {
            Step::Claim(_) => 1,
            Step::Rule { substitution, .. } if nested => 1 + substitution.len(),
            Step::Rule {
                substitution,
                premises,
                ..
            } => 1 + substitution.len() + premises.len(),
        })
        .sum();
    (steps.len() + 4 * numbers) as u64
}

/// Unfolds an ordered derivation: every use of a step becomes a copy of
/// that step and of the steps below it. A tree above `ceiling` steps is
/// not built.
pub(crate) fn unfold(ordered: &[Step], ceiling: u64) -> Result<Tree, Disorder> {
    let mut sizes: Vec<u64> = Vec::with_capacity(ordered.len());
    for step in ordered {
        let mut size = 1_u64;
        for &premise in premises(step) {
            let below = sizes.get(premise as usize).ok_or(Disorder::Later)?;
            size = size.saturating_add(*below);
        }
        sizes.push(size);
    }
    let total = sizes.last().copied().unwrap_or(0);
    if total > ceiling {
        return Ok(Tree::Stopped(total));
    }
    // The tree is written from its root down, so each copy is written at
    // the position before the last one written, and the array is reversed.
    let mut tree = Vec::new();
    let mut pending: Vec<usize> = ordered.len().checked_sub(1).into_iter().collect();
    let mut place = total;
    while let Some(at) = pending.pop() {
        place -= 1;
        let mut end = place;
        let mut copies = Vec::new();
        for &premise in premises(&ordered[at]).iter().rev() {
            copies.push(u32::try_from(end - 1).unwrap_or(u32::MAX));
            end -= sizes[premise as usize];
        }
        copies.reverse();
        pending.extend(premises(&ordered[at]).iter().map(|&each| each as usize));
        tree.push(rebased(&ordered[at], copies));
    }
    tree.reverse();
    Ok(Tree::Built(tree))
}

/// The steps of a derivation under a fixed permutation that keeps the last
/// step, which is the conclusion, in its place. A premise names the new
/// position of its step, and one outside the array stays outside it.
pub(crate) fn permute(ordered: &[Step]) -> Vec<Step> {
    // `source[at]` is the step that moves to `at`.
    let mut source: Vec<usize> = (0..ordered.len()).collect();
    let mut random = Random::new(SEED);
    for bound in (2..ordered.len()).rev() {
        source.swap(bound - 1, random.below(bound));
    }
    let mut target = vec![0; source.len()];
    for (at, &from) in (0_u32..).zip(&source) {
        target[from] = at;
    }
    let moved = |&premise: &u32| target.get(premise as usize).copied().unwrap_or(premise);
    source
        .iter()
        .map(|&from| {
            rebased(
                &ordered[from],
                premises(&ordered[from]).iter().map(moved).collect(),
            )
        })
        .collect()
}

/// Puts the steps the last step rests on in topological order, with the
/// last step at the end.
///
/// The pass walks from the last step and reads each premise once. It
/// reaches a step by its position and searches no structure.
pub(crate) fn order(unordered: &[Step]) -> Result<(Vec<Step>, Ordering), Disorder> {
    let mut work = Ordering::default();
    let mut marks = vec![Mark::Untouched; unordered.len()];
    let mut ordered = Vec::with_capacity(unordered.len());
    // The position of the next step written.
    let mut next = 0_u32;
    // The open steps, each with the new positions of the premises read.
    let mut open: Vec<(usize, Vec<u32>)> = Vec::new();
    let mut entered = unordered.len().checked_sub(1);
    loop {
        if let Some(at) = entered.take() {
            marks[at] = Mark::Open;
            work.marked += 1;
            work.marks += 1;
            open.push((at, Vec::with_capacity(premises(&unordered[at]).len())));
        }
        let Some((at, placed)) = open.last_mut() else {
            return Ok((ordered, work));
        };
        let step = &unordered[*at];
        if let Some(&premise) = premises(step).get(placed.len()) {
            let premise = premise as usize;
            work.read += 1;
            match marks.get(premise).ok_or(Disorder::Outside)? {
                Mark::Open => return Err(Disorder::Cycle),
                Mark::Done(place) => placed.push(*place),
                Mark::Untouched => entered = Some(premise),
            }
        } else {
            let place = next;
            next += 1;
            marks[*at] = Mark::Done(place);
            work.marks += 1;
            work.written += 1;
            ordered.push(rebased(step, std::mem::take(placed)));
            open.pop();
            // The step that led here waits for this position.
            if let Some((_, placed)) = open.last_mut() {
                placed.push(place);
            }
        }
    }
}
