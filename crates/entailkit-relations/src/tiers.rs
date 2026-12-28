// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The runs of one relation by size, and the merge of runs.

use alloc::vec::Vec;
use core::mem;
use core::mem::size_of;

use entailkit_core::{Account, Quantity, Scratch, bytes_of};

use crate::run::{Cursor, Rows, Run, reading};

/// The runs of one relation.
///
/// The newest run holds the rows of the last push. The settled runs hold
/// the rows of every push before it, and each settled run has more than
/// twice the rows of the next. A row is in one run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tiers {
    settled: Vec<Run>,
    newest: Run,
}

/// What a push does to the tiers it was planned on.
#[derive(Debug)]
pub struct Push {
    /// The settled runs that stay as they are.
    keep: usize,
    /// The merge of the other settled runs and the run that settles.
    tail: Option<Run>,
    newest: Run,
    /// The entries that the list of settled runs grows to, when it does.
    room: Option<usize>,
}

impl Tiers {
    /// The runs that have rows, the settled ones first.
    pub fn runs(&self) -> impl Iterator<Item = &Run> {
        let runs = self.settled.iter().chain([&self.newest]);
        runs.filter(|run| !run.is_empty())
    }

    /// The settled runs. Each has rows.
    #[must_use]
    pub fn settled(&self) -> &[Run] {
        &self.settled
    }

    /// The run of the last push.
    #[must_use]
    pub const fn newest(&self) -> &Run {
        &self.newest
    }

    /// The one run that has rows, or the newest run when none has.
    /// Returns `None` when several runs have rows.
    #[must_use]
    pub fn sole(&self) -> Option<&Run> {
        let mut runs = self.runs();
        let first = runs.next();
        runs.next()
            .is_none()
            .then_some(first.unwrap_or(&self.newest))
    }

    /// The number of rows.
    #[must_use]
    pub fn rows(&self) -> u64 {
        self.runs().fold(0, |sum, run| sum + run.rows())
    }

    /// The bytes of the stored form of every run.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.runs().fold(0, |sum, run| sum + run.bytes())
    }

    /// The bytes the tiers request besides themselves.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let listed = bytes_of::<Run>(self.settled.capacity());
        let runs = self.settled.iter().chain([&self.newest]);
        runs.fold(listed, |sum, run| sum + run.memory())
    }

    /// Plans the push of a run and changes nothing.
    ///
    /// The run becomes the newest and the run it replaces settles. The
    /// settled runs then merge from the smallest for as long as one has at
    /// most twice the rows of those merged after it, in one pass over all
    /// of them. No row of the run may be in the tiers.
    ///
    /// The merge is held as memory beside the runs it reads, and
    /// [`Tiers::install`] gives those back.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn push<A: Account + ?Sized>(&self, run: Run, account: &mut A) -> Result<Push, A::Stop> {
        let mut keep = self.settled.len();
        if !self.newest.is_empty() {
            let mut rows = self.newest.rows();
            for older in self.settled.iter().rev() {
                if older.rows() > rows.saturating_mul(2) {
                    break;
                }
                rows = rows.saturating_add(older.rows());
                keep -= 1;
            }
        }
        let merge = keep < self.settled.len();
        let grows = !self.newest.is_empty() && !merge && keep == self.settled.capacity();
        let room = grows.then(|| keep.saturating_mul(2).max(4));
        if let Some(room) = room {
            account.hold(Quantity::Memory, bytes_of::<Run>(room))?;
        }
        let tail = if merge {
            let count = self.settled.len() - keep + 1;
            let bytes = bytes_of::<&Run>(count);
            account.hold(Quantity::Memory, bytes)?;
            let mut inputs = Vec::with_capacity(count);
            inputs.push(&self.newest);
            inputs.extend(self.settled[keep..].iter().rev());
            let result = merged(&inputs, &mut |_| true, account);
            drop(inputs);
            account.release(Quantity::Memory, bytes);
            Some(result?)
        } else {
            None
        };
        Ok(Push {
            keep,
            tail,
            newest: run,
            room,
        })
    }

    /// Applies a push to the tiers it was planned on, which have not
    /// changed since, and gives back the memory of the runs that were
    /// merged.
    pub fn install<A: Account + ?Sized>(&mut self, push: Push, account: &mut A) {
        let settling = mem::replace(&mut self.newest, push.newest);
        if let Some(tail) = push.tail {
            let merged = self.settled.drain(push.keep..).chain([settling]);
            let given = merged.fold(0, |sum, run| sum + run.memory());
            account.release(Quantity::Memory, given);
            self.settled.push(tail);
            return;
        }
        if let Some(room) = push.room {
            let before = bytes_of::<Run>(self.settled.capacity());
            let more = room.saturating_sub(self.settled.len());
            self.settled.reserve_exact(more);
            account.release(Quantity::Memory, before);
        }
        if settling.is_empty() {
            account.release(Quantity::Memory, settling.memory());
        } else {
            self.settled.push(settling);
        }
    }

    /// Makes one run the only run and gives back the memory of the others.
    pub fn replace<A: Account + ?Sized>(&mut self, run: Run, account: &mut A) {
        let before = self.memory();
        self.settled = Vec::new();
        self.newest = Run::default();
        account.release(Quantity::Memory, before);
        self.newest = run;
    }
}

/// The rows of several runs in order, as one run, without the rows whose
/// annotation `keep` refuses.
///
/// The runs have one arity and no row in common. The merge reads every run
/// once in order and spends [`Run::lines`] of each, and it spends
/// [`Run::lines`] of the result as it builds it. A run of another arity
/// than the first run that has rows is left out.
///
/// The result is held as memory at [`Run::memory`] beside the runs it reads.
///
/// # Errors
///
/// Returns the first stop of the account.
pub fn merged<A: Account + ?Sized>(
    runs: &[&Run],
    keep: &mut impl FnMut(u64) -> bool,
    account: &mut A,
) -> Result<Run, A::Stop> {
    let mut filled = runs.iter().filter(|run| !run.is_empty());
    let Some(arity) = filled.next().map(|run| run.arity()) else {
        return Ok(Run::default());
    };
    let mut scratch = Scratch::default();
    let source = reading(arity).saturating_add(size_of::<u64>() as u64);
    scratch.hold(source.saturating_mul(runs.len() as u64), account)?;
    let mut sources: Vec<(Cursor<'_>, bool)> = Vec::with_capacity(runs.len());
    for run in runs
        .iter()
        .filter(|run| !run.is_empty() && run.arity() == arity)
    {
        account.spend(run.lines())?;
        let mut cursor = run.cursor();
        let live = cursor.advance();
        sources.push((cursor, live));
    }
    let mut rows = Rows::new(arity, account)?;
    loop {
        let live = sources.iter_mut().filter(|(_, live)| *live);
        let least = live.min_by(|(left, _), (right, _)| left.head.cmp(&right.head));
        let Some((cursor, live)) = least else {
            break;
        };
        if keep(cursor.note) {
            rows.push(&cursor.head, cursor.note, account)?;
        }
        *live = cursor.advance();
    }
    let run = rows.finish(account)?;
    scratch.end(account);
    Ok(run)
}
