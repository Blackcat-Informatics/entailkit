// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Sorted rows stored by column, and the search for the rows that begin
//! with a key.
//!
//! The search narrows one column at a time. It keeps the key of the search
//! before and the rows each of its prefixes begins, so a key that shares a
//! prefix with that key starts from the rows of the shared prefix. In the
//! first column that differs it starts from the rows of the search before:
//! a greater value is sought forward from them at growing distances, and a
//! smaller one below them. The end of the rows that hold the value is
//! sought at growing distances from where as many rows as the search
//! before found would end. Keys that begin about as many rows each are
//! therefore bounded in a few probes.

use alloc::vec;
use alloc::vec::Vec;
use core::mem::size_of;

use entailkit_core::{Account, Quantity, bytes_of};

use crate::column::{Builder, Column, Values};
use crate::lines::Reader;

/// The id a value of a column of ids reads as: its low four bytes. A
/// column of ids holds no value above the greatest id, so no id is lost.
pub(crate) const fn id(value: u64) -> u32 {
    let [a, b, c, d, ..] = value.to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

/// Sorted, distinct rows of one arity, each with one annotation.
///
/// A row is a list of ids and the rows are in the order of those lists. A
/// run is immutable: a join, a merge or the removal of duplicates builds
/// another. A run without rows reads as no arity.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Run {
    /// The ids at each position of the rows.
    columns: Vec<Column>,
    /// The annotations of the rows.
    notes: Column,
    rows: u64,
}

impl Run {
    /// The number of ids in a row.
    #[must_use]
    pub fn arity(&self) -> usize {
        self.columns.len()
    }

    /// The number of rows.
    #[must_use]
    pub const fn rows(&self) -> u64 {
        self.rows
    }

    /// The number of rows.
    #[must_use]
    pub const fn len(&self) -> u64 {
        self.rows
    }

    /// Whether the run has no row.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.rows == 0
    }

    /// The bytes of the stored form.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let columns = self.columns.iter().chain([&self.notes]);
        columns.fold(0, |sum, column| sum + column.bytes())
    }

    /// The bytes the run requests besides itself. It reads no row, and takes
    /// one look at each column.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let listed = bytes_of::<Column>(self.columns.capacity());
        let columns = self.columns.iter().chain([&self.notes]);
        columns.fold(listed, |sum, column| sum + column.memory())
    }

    /// The steps of a pass in order over the whole run.
    #[must_use]
    pub fn lines(&self) -> u64 {
        let columns = self.columns.iter().chain([&self.notes]);
        columns.fold(0, |sum, column| sum + column.lines())
    }

    /// Reads every row in order and gives each, with its annotation, to
    /// `visit`. The pass spends [`Run::lines`] before the first row, and
    /// `visit` spends its own work from the account it receives.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account or of `visit`.
    pub fn each<E, A>(
        &self,
        visit: &mut impl FnMut(&[u32], u64, &mut A) -> Result<(), E>,
        account: &mut A,
    ) -> Result<(), E>
    where
        A: Account + ?Sized,
        E: From<A::Stop>,
    {
        if self.rows == 0 {
            return Ok(());
        }
        account.spend(self.lines())?;
        let reading = reading(self.arity());
        account.hold(Quantity::Memory, reading)?;
        let mut rows = Cursor::new(self);
        while rows.advance() {
            visit(&rows.head, rows.note, account)?;
        }
        account.release(Quantity::Memory, reading);
        Ok(())
    }

    /// The rows in order.
    pub(crate) fn cursor(&self) -> Cursor<'_> {
        Cursor::new(self)
    }

    /// The column of one position of the rows.
    pub(crate) fn column(&self, position: usize) -> Option<&Column> {
        self.columns.get(position)
    }

    /// The column of the annotations.
    pub(crate) const fn notes(&self) -> &Column {
        &self.notes
    }
}

/// The most bytes that reading a run of an arity in order requests.
pub(crate) const fn reading(arity: usize) -> u64 {
    let cursor = size_of::<Cursor<'_>>() as u64;
    let column = (size_of::<Values<'_>>() + size_of::<u32>()) as u64;
    cursor.saturating_add(column.saturating_mul(arity as u64))
}

/// The most bytes that searching a run of an arity requests.
#[must_use]
pub const fn seeking(arity: usize) -> u64 {
    let seek = size_of::<Seek<'_>>() as u64;
    let column = size_of::<u32>() + size_of::<(u64, u64)>() + size_of::<Reader>();
    seek.saturating_add((column as u64).saturating_mul(arity as u64))
}

/// The rows of a run in order, one at a time.
#[derive(Debug)]
pub(crate) struct Cursor<'a> {
    columns: Vec<Values<'a>>,
    notes: Values<'a>,
    /// The row the cursor is at.
    pub(crate) head: Vec<u32>,
    /// The annotation of that row.
    pub(crate) note: u64,
}

impl<'a> Cursor<'a> {
    fn new(run: &'a Run) -> Self {
        let columns = run.columns.iter();
        Self {
            columns: columns.map(|column| column.values(0, run.rows)).collect(),
            notes: run.notes.values(0, run.rows),
            head: vec![0; run.columns.len()],
            note: 0,
        }
    }

    /// Moves to the next row and returns whether there is one.
    pub(crate) fn advance(&mut self) -> bool {
        let Some(note) = self.notes.next() else {
            return false;
        };
        self.note = note;
        for (slot, column) in self.head.iter_mut().zip(&mut self.columns) {
            *slot = column.next().map_or(u32::MAX, id);
        }
        true
    }
}

/// A run under construction. Rows arrive in order.
#[derive(Debug)]
pub(crate) struct Rows {
    columns: Vec<Builder>,
    notes: Builder,
    len: u64,
}

impl Rows {
    /// A builder of rows of one arity.
    pub(crate) fn new<A: Account + ?Sized>(arity: usize, account: &mut A) -> Result<Self, A::Stop> {
        account.hold(Quantity::Memory, bytes_of::<Builder>(arity))?;
        let mut columns = Vec::with_capacity(arity);
        columns.resize_with(arity, Builder::default);
        Ok(Self {
            columns,
            notes: Builder::default(),
            len: 0,
        })
    }

    /// Appends a row with its annotation.
    pub(crate) fn push<A: Account + ?Sized>(
        &mut self,
        row: &[u32],
        note: u64,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        for (column, &value) in self.columns.iter_mut().zip(row) {
            column.push(u64::from(value), account)?;
        }
        self.notes.push(note, account)?;
        self.len += 1;
        Ok(())
    }

    /// The run of the rows appended. It stays held as memory at
    /// [`Run::memory`].
    pub(crate) fn finish<A: Account + ?Sized>(self, account: &mut A) -> Result<Run, A::Stop> {
        let arity = self.columns.len();
        let run = if self.len == 0 {
            Run::default()
        } else {
            account.hold(Quantity::Memory, bytes_of::<Column>(arity))?;
            let mut columns = Vec::with_capacity(arity);
            for column in self.columns {
                columns.push(column.finish(account)?);
            }
            Run {
                columns,
                notes: self.notes.finish(account)?,
                rows: self.len,
            }
        };
        account.release(Quantity::Memory, bytes_of::<Builder>(arity));
        Ok(run)
    }
}

/// A search of one run for the rows that begin with a key.
///
/// A search remembers the search before it: the ids a key shares with the
/// start of the key before it are not sought again. The rows a search
/// finds do not depend on the searches before it, and the steps it spends
/// do.
#[derive(Debug)]
pub struct Seek<'a> {
    run: &'a Run,
    key: Vec<u32>,
    /// The rows that begin with each prefix of `key`.
    spans: Vec<(u64, u64)>,
    readers: Vec<Reader>,
    notes: Reader,
}

impl<'a> Seek<'a> {
    /// A search of a run that has sought nothing.
    #[must_use]
    pub fn new(run: &'a Run) -> Self {
        Self {
            run,
            key: Vec::with_capacity(run.arity()),
            spans: Vec::with_capacity(run.arity()),
            readers: vec![Reader::new(); run.arity()],
            notes: Reader::new(),
        }
    }

    /// The rows that begin with a key, as the position of the first and
    /// the position after the last. A key longer than a row begins no row.
    /// The search spends one step for each line of the run it brings in.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn range<A: Account + ?Sized>(
        &mut self,
        key: &[u32],
        account: &mut A,
    ) -> Result<(u64, u64), A::Stop> {
        if key.len() > self.run.arity() {
            return Ok((0, 0));
        }
        let agree = |(held, wanted): &(&u32, &u32)| held == wanted;
        let shared = self.key.iter().zip(key).take_while(agree).count();
        let before = self.key.get(shared).copied();
        let hint = before.zip(self.spans.get(shared).copied());
        self.key.truncate(shared);
        self.spans.truncate(shared);
        let mut span = self.spans.last().copied().unwrap_or((0, self.run.rows));
        for (column, &value) in key.iter().enumerate().skip(shared) {
            if span.0 < span.1 {
                let hint = hint.filter(|_| column == shared);
                span = self.narrow(column, value, span, hint, account)?;
            }
            self.key.push(value);
            self.spans.push(span);
        }
        Ok(span)
    }

    /// The annotation of the row at a position. The read spends one step,
    /// or none when the read before it brought in the same line.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn note<A: Account + ?Sized>(
        &mut self,
        row: u64,
        account: &mut A,
    ) -> Result<Option<u64>, A::Stop> {
        let Some((note, steps)) = self.run.notes.probe(row, &mut self.notes) else {
            return Ok(None);
        };
        if steps > 0 {
            account.spend(steps)?;
        }
        Ok(Some(note))
    }

    /// The rows of a span that hold a value in a column. `hint` is the
    /// value the search before sought in this column and the rows of the
    /// same span that hold it.
    fn narrow<A: Account + ?Sized>(
        &mut self,
        column: usize,
        value: u32,
        (low, high): (u64, u64),
        hint: Option<(u32, (u64, u64))>,
        account: &mut A,
    ) -> Result<(u64, u64), A::Stop> {
        let run = self.run;
        let Some(held) = run.columns.get(column) else {
            return Ok((low, low));
        };
        let Some(reader) = self.readers.get_mut(column) else {
            return Ok((low, low));
        };
        let mut search = Search { held, reader };
        let wanted = u64::from(value);
        let first = match hint {
            Some((before, (_, end))) if before < value => {
                search.gallop(wanted, end.clamp(low, high), high, account)?
            }
            Some((_, (start, _))) => search.bisect(wanted, low, start.clamp(low, high), account)?,
            None => search.bisect(wanted, low, high, account)?,
        };
        if first == high || !search.below(wanted + 1, first, account)? {
            return Ok((first, first));
        }
        let length = hint.map_or(1, |(_, (start, end))| (end - start).max(1));
        let guess = first.saturating_add(length).min(high);
        let last = search.around(wanted + 1, guess, first + 1, high, account)?;
        Ok((first, last))
    }
}

/// A search of one column for the first row that holds at least a bound.
/// The rows it searches ascend in the column.
struct Search<'a> {
    held: &'a Column,
    reader: &'a mut Reader,
}

impl Search<'_> {
    /// The first row from `low` to `high` that holds at least a bound, by
    /// probes at growing distances from `low`.
    fn gallop<A: Account + ?Sized>(
        &mut self,
        bound: u64,
        low: u64,
        high: u64,
        account: &mut A,
    ) -> Result<u64, A::Stop> {
        let (mut floor, mut at, mut stride) = (low, low, 1_u64);
        while at < high && self.below(bound, at, account)? {
            floor = at + 1;
            at = at.saturating_add(stride);
            stride = stride.saturating_mul(2);
        }
        self.bisect(bound, floor, at.min(high), account)
    }

    /// The first row from `low` to `high` that holds at least a bound, by
    /// probes at growing distances from a guess between them: forward
    /// from the guess, and backward from it when its row holds at least
    /// the bound.
    fn around<A: Account + ?Sized>(
        &mut self,
        bound: u64,
        guess: u64,
        low: u64,
        high: u64,
        account: &mut A,
    ) -> Result<u64, A::Stop> {
        let reached = self.gallop(bound, guess, high, account)?;
        if reached > guess {
            return Ok(reached);
        }
        let (mut ceiling, mut stride) = (guess, 1_u64);
        while ceiling > low {
            let at = ceiling.saturating_sub(stride).max(low);
            if self.below(bound, at, account)? {
                return self.bisect(bound, at + 1, ceiling, account);
            }
            ceiling = at;
            stride = stride.saturating_mul(2);
        }
        Ok(low)
    }

    /// The first row from `low` to `high` that holds at least a bound, by
    /// halving.
    fn bisect<A: Account + ?Sized>(
        &mut self,
        bound: u64,
        mut low: u64,
        mut high: u64,
        account: &mut A,
    ) -> Result<u64, A::Stop> {
        while low < high {
            let middle = low + (high - low) / 2;
            if self.below(bound, middle, account)? {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        Ok(low)
    }

    /// Whether the row at a position holds less than a bound. A position
    /// past the column holds no less.
    fn below<A: Account + ?Sized>(
        &mut self,
        bound: u64,
        at: u64,
        account: &mut A,
    ) -> Result<bool, A::Stop> {
        let Some((held, steps)) = self.held.probe(at, self.reader) else {
            return Ok(false);
        };
        if steps > 0 {
            account.spend(steps)?;
        }
        Ok(held < bound)
    }
}
