// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Candidate rows of one relation: their sort, and the run of those the
//! relation does not hold.

use alloc::vec;
use alloc::vec::Vec;
use core::mem;

use entailkit_core::{Account, Quantity, Scratch, bytes_of, grow, lists_bytes};

use crate::join::Solutions;
use crate::lines::lines;
use crate::pattern::Slot;
use crate::run::{Rows, Run, Seek, id, seeking};

/// The largest input the sort hands to a comparison sort.
const TINY: usize = 32;
/// The lines of the counts of one byte place.
const COUNTS: u64 = 32;
/// The words a record holds besides its row: the two halves of its
/// number.
const TAIL: usize = 2;

/// A byte place of a key: a column and the shift of a byte of it.
type Place = (usize, u32);

/// The number of a record from the two words that hold it.
fn number(words: &[u32]) -> u64 {
    let half = |at: usize| u64::from(words.get(at).copied().unwrap_or(0));
    half(0) | (half(1) << 32)
}

/// The two words that hold the number of a record.
const fn words(number: u64) -> [u32; TAIL] {
    [id(number), id(number >> 32)]
}

/// The byte of a record at a byte place.
fn digit(record: &[u32], (column, shift): Place) -> usize {
    let [byte, ..] = (record.get(column).copied().unwrap_or(0) >> shift).to_le_bytes();
    usize::from(byte)
}

/// Candidate rows of one arity, each with the number of its candidate.
///
/// A record is a row of ids and a number. Numbers count from zero in the
/// order the records were added, so a record names the candidate it came
/// from after the records are sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Records {
    arity: usize,
    words: Vec<u32>,
    count: u64,
}

impl Records {
    /// No records, for rows of one arity.
    #[must_use]
    pub const fn new(arity: usize) -> Self {
        Self {
            arity,
            words: Vec::new(),
            count: 0,
        }
    }

    /// The number of records, which is the number of the next one.
    #[must_use]
    pub const fn len(&self) -> u64 {
        self.count
    }

    /// Whether there is no record.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The bytes of the records.
    fn bytes(&self) -> u64 {
        4 * self.words.len() as u64
    }

    /// The bytes the records request besides themselves.
    #[must_use]
    pub const fn memory(&self) -> u64 {
        bytes_of::<u32>(self.words.capacity())
    }

    /// Spends the lines the records grow onto when some more are added, and
    /// makes room for them.
    fn grow<A: Account + ?Sized>(&mut self, added: usize, account: &mut A) -> Result<(), A::Stop> {
        let stride = self.arity + TAIL;
        let after = self.bytes() + 4 * stride as u64 * added as u64;
        match lines(after) - lines(self.bytes()) {
            0 => {}
            steps => account.spend(steps)?,
        }
        grow(&mut self.words, stride.saturating_mul(added), account)
    }

    /// Adds one row as a record. A row of another arity adds nothing.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn push<A: Account + ?Sized>(
        &mut self,
        row: &[u32],
        account: &mut A,
    ) -> Result<(), A::Stop> {
        if row.len() != self.arity {
            return Ok(());
        }
        self.grow(1, account)?;
        self.words.extend_from_slice(row);
        self.words.extend(words(self.count));
        self.count += 1;
        Ok(())
    }

    /// Adds the row a head pattern reads in each solution, in the order of
    /// the solutions. The pass spends the lines of the solutions it reads
    /// and the lines the records grow onto. A head of another arity, and
    /// a head that names a variable the solutions do not bind, adds
    /// nothing.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn extend<A: Account + ?Sized>(
        &mut self,
        solutions: &Solutions,
        head: &[Slot<u32>],
        account: &mut A,
    ) -> Result<(), A::Stop> {
        let added = solutions.len();
        let column = |slot: &Slot<u32>| match *slot {
            Slot::Constant(_) => Some(None),
            Slot::Variable(variable) => solutions.column(variable).map(Some),
        };
        if head.len() != self.arity || added == 0 {
            return Ok(());
        }
        let mut scratch = Scratch::default();
        // The list of the columns grows by itself.
        let listed = lists_bytes::<Option<&[u32]>>(1, head.len());
        scratch.hold(listed, account)?;
        let Some(columns) = head.iter().map(column).collect::<Option<Vec<_>>>() else {
            scratch.end(account);
            return Ok(());
        };
        let read = columns.iter().flatten().count() as u64;
        if read > 0 {
            account.spend(read * lines(4 * added as u64))?;
        }
        self.grow(added, account)?;
        let stride = self.arity + TAIL;
        let before = self.words.len();
        self.words.resize(before + added * stride, 0);
        let mut count = self.count;
        let fresh = self.words.get_mut(before..).unwrap_or(&mut []);
        for (position, (slot, column)) in head.iter().zip(&columns).enumerate() {
            let records = fresh.chunks_exact_mut(stride);
            let slots = records.filter_map(|record| record.get_mut(position));
            match (slot, column) {
                (Slot::Constant(value), _) => slots.for_each(|slot| *slot = *value),
                (_, Some(values)) => slots.zip(*values).for_each(|(slot, value)| *slot = *value),
                (Slot::Variable(_), None) => {}
            }
        }
        for record in fresh.chunks_exact_mut(stride) {
            if let Some(tail) = record.get_mut(self.arity..) {
                tail.copy_from_slice(&words(count));
            }
            count += 1;
        }
        self.count = count;
        scratch.end(account);
        Ok(())
    }

    /// Sorts the records by their rows and keeps the order of equal rows.
    ///
    /// At most 32 records are sorted by comparison for two passes. More
    /// records are read once to find the bytes of their rows that differ
    /// between records, and records that already ascend end there.
    /// Otherwise the sort counts those bytes in one pass and 32 lines for
    /// each such byte, and moves the records once for each such byte,
    /// which is two passes.
    ///
    /// The sort holds as memory a second copy of the records and the counts.
    /// It gives them back at its end, and the sorted records stay held at
    /// [`Sorted::memory`].
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn sort<A: Account + ?Sized>(mut self, account: &mut A) -> Result<Sorted, A::Stop> {
        let stride = self.arity + TAIL;
        let pass = lines(self.bytes());
        let mut scratch = Scratch::default();
        scratch.hold(bytes_of::<(u32, u32, [Place; 4])>(self.arity), account)?;
        if self.words.len() / stride > TINY {
            account.spend(pass)?;
            let places = self.places();
            if !places.is_empty() {
                account.spend(pass + COUNTS * places.len() as u64)?;
                scratch.hold(bytes_of::<[usize; 256]>(places.len()), account)?;
                let counts = self.counts(&places);
                let copied = bytes_of::<u32>(self.words.len());
                account.hold(Quantity::Memory, copied)?;
                let mut spare = vec![0; self.words.len()];
                for (table, &place) in counts.iter().zip(&places) {
                    account.spend(2 * pass)?;
                    self.scatter(table, place, &mut spare);
                    mem::swap(&mut self.words, &mut spare);
                }
                account.release(Quantity::Memory, bytes_of::<u32>(spare.capacity()));
            }
        } else if self.words.len() / stride > 1 {
            account.spend(2 * pass)?;
            scratch.hold(bytes_of::<&[u32]>(TINY), account)?;
            account.hold(Quantity::Memory, bytes_of::<u32>(self.words.len()))?;
            let mut records: Vec<&[u32]> = self.words.chunks_exact(stride).collect();
            records.sort_by_key(|record| record.get(..self.arity));
            let before = self.memory();
            self.words = records.concat();
            account.release(Quantity::Memory, before);
        }
        scratch.end(account);
        Ok(Sorted {
            arity: self.arity,
            words: self.words,
        })
    }

    /// The byte places that differ between the rows of the records, the
    /// least significant first, or none when the rows already ascend.
    fn places(&self) -> Vec<Place> {
        let stride = self.arity + TAIL;
        let (mut every, mut any) = (vec![u32::MAX; self.arity], vec![0; self.arity]);
        let (mut ascending, mut before) = (true, None);
        for record in self.words.chunks_exact(stride) {
            let row = record.get(..self.arity);
            for ((every, any), &word) in every.iter_mut().zip(&mut any).zip(record) {
                *every &= word;
                *any |= word;
            }
            ascending &= before <= row;
            before = row;
        }
        let mut places = Vec::with_capacity(4 * self.arity);
        if ascending {
            return places;
        }
        for (column, (every, any)) in every.iter().zip(&any).enumerate().rev() {
            let differs = every ^ any;
            let shifts = [0, 8, 16, 24].into_iter();
            let varying = shifts.filter(|shift| (differs >> shift) & 0xff != 0);
            places.extend(varying.map(|shift| (column, shift)));
        }
        places
    }

    /// How often each byte occurs at each byte place.
    fn counts(&self, places: &[Place]) -> Vec<[usize; 256]> {
        let mut counts = vec![[0_usize; 256]; places.len()];
        for record in self.words.chunks_exact(self.arity + TAIL) {
            for (table, &place) in counts.iter_mut().zip(places) {
                table[digit(record, place)] += 1;
            }
        }
        counts
    }

    /// Writes the records into `spare` in the order of their byte at one
    /// place, and keeps the order of records that agree there.
    fn scatter(&self, table: &[usize; 256], place: Place, spare: &mut [u32]) {
        let stride = self.arity + TAIL;
        let mut next = [0_usize; 256];
        let mut sum = 0;
        for (slot, held) in next.iter_mut().zip(table) {
            *slot = sum;
            sum += held;
        }
        for record in self.words.chunks_exact(stride) {
            let slot = &mut next[digit(record, place)];
            if let Some(target) = spare.get_mut(*slot * stride..(*slot + 1) * stride) {
                target.copy_from_slice(record);
            }
            *slot += 1;
        }
    }
}

/// Records in the order of their rows. Records of one row are in the
/// order of their numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sorted {
    arity: usize,
    words: Vec<u32>,
}

impl Sorted {
    /// The bytes the records request besides themselves.
    #[must_use]
    pub const fn memory(&self) -> u64 {
        bytes_of::<u32>(self.words.capacity())
    }

    /// The run of the rows that no held run holds, and the candidate kept
    /// for each of those rows, in row order.
    ///
    /// The rows of the run are annotated from `first` on in row order. For
    /// each row that is not held, `pick` receives the ascending numbers of
    /// the records of that row and the account, and returns the number to
    /// keep. It is asked before the row is written, so it can hold what the
    /// row counts as. A held run of another arity holds no row.
    ///
    /// The pass spends the lines of the records, the lines each search of
    /// a held run brings in until one holds the row, and [`Run::lines`] of
    /// the run it builds. The run and the list of candidates stay held as
    /// memory, at [`Run::memory`] and at the capacity of the list.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account or of `pick`.
    pub fn run<E, A>(
        &self,
        held: &[&Run],
        first: u64,
        pick: &mut impl FnMut(&[u64], &mut A) -> Result<u64, E>,
        account: &mut A,
    ) -> Result<(Run, Vec<u64>), E>
    where
        A: Account + ?Sized,
        E: From<A::Stop>,
    {
        if self.words.is_empty() {
            return Ok((Run::default(), Vec::new()));
        }
        account.spend(lines(4 * self.words.len() as u64))?;
        let fits = |run: &&Run| !run.is_empty() && run.arity() == self.arity;
        let mut scratch = Scratch::default();
        let seeking = seeking(self.arity).saturating_mul(held.len() as u64);
        scratch.hold(seeking, account)?;
        let mut seeks: Vec<Seek<'_>> = Vec::with_capacity(held.len());
        seeks.extend(held.iter().copied().filter(fits).map(Seek::new));
        let mut rows = Rows::new(self.arity, account)?;
        let (mut chosen, mut group) = (Vec::new(), Vec::new());
        let mut records = self.words.chunks_exact(self.arity + TAIL).peekable();
        while let Some(record) = records.next() {
            let Some((row, tail)) = record.split_at_checked(self.arity) else {
                continue;
            };
            scratch.grow(&mut group, 1, account)?;
            group.push(number(tail));
            if records
                .peek()
                .is_some_and(|next| next.get(..self.arity) == Some(row))
            {
                continue;
            }
            let mut found = false;
            for seek in &mut seeks {
                let (low, high) = seek.range(row, account)?;
                found = low < high;
                if found {
                    break;
                }
            }
            if !found {
                let kept = pick(&group, account)?;
                rows.push(row, first.saturating_add(chosen.len() as u64), account)?;
                grow(&mut chosen, 1, account)?;
                chosen.push(kept);
            }
            group.clear();
        }
        let run = rows.finish(account)?;
        scratch.end(account);
        Ok((run, chosen))
    }
}
