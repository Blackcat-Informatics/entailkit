// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The ways the first literals of a rule body hold, and the step of a
//! join that extends all of them by one literal.
//!
//! The solutions are stored by column: one column of ids for each bound
//! variable and one column of annotations for each literal. A step seeks,
//! for each solution and run, the rows that begin with the leading
//! positions whose ids are known, and compares a known id at a later
//! position row by row.

use alloc::vec;
use alloc::vec::Vec;
use core::{convert, iter};

use entailkit_core::{Account, Quantity, Scratch, bytes_of};

use crate::lines::{Reader, line, lines};
use crate::pattern::Slot;
use crate::run::{Run, Seek, id, seeking};

/// The bytes of the rows one solution reads from one run: two positions.
const BOUNDS: u64 = 16;

/// What a position of a pattern does in one step of a join.
#[derive(Debug, Clone, Copy)]
enum Role {
    /// The row holds this id.
    Constant(u32),
    /// The row holds the value an earlier literal gave this variable.
    Bound(usize),
    /// The row gives this variable its value.
    Free(usize),
    /// The row holds what it holds at this earlier position.
    Same(usize),
}

impl Role {
    /// Whether the id of the position is known before a row is read.
    const fn fixed(self) -> bool {
        matches!(self, Self::Constant(_) | Self::Bound(_))
    }
}

/// The ways some first literals of a rule body hold.
///
/// A solution gives a value to each variable those literals bind and
/// names, for each literal, the annotation of the row it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solutions {
    len: usize,
    /// The value of each variable in each solution, or `None` for a
    /// variable no literal has bound.
    values: Vec<Option<Vec<u32>>>,
    /// The annotation of the row each literal reads in each solution.
    facts: Vec<Vec<u64>>,
    ordered: bool,
}

impl Solutions {
    /// The one way no literal holds, over a number of variables. It spends
    /// one step per variable before it takes their list, and is held as
    /// memory at [`Solutions::memory`].
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn start<A: Account + ?Sized>(variables: usize, account: &mut A) -> Result<Self, A::Stop> {
        account.spend(variables as u64)?;
        account.hold(Quantity::Memory, table(variables, 0))?;
        Ok(Self {
            len: 1,
            values: vec![None; variables],
            facts: Vec::new(),
            ordered: true,
        })
    }

    /// The bytes the solutions request besides themselves, with those of
    /// one [`Probe`] of them.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let table = table(self.values.capacity(), self.facts.capacity());
        let values = self.values.iter().flatten();
        let values = values.fold(table, |sum, column| {
            sum + bytes_of::<u32>(column.capacity())
        });
        let facts = self.facts.iter();
        facts.fold(values, |sum, column| {
            sum + bytes_of::<u64>(column.capacity())
        })
    }

    /// The number of solutions.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether there is no solution.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether the solutions are in the order of the rows their literals
    /// read, the first literal first. That holds while each step reads at
    /// most one run that has rows.
    #[must_use]
    pub const fn ordered(&self) -> bool {
        self.ordered
    }

    /// A reader of single solutions. It takes no list before its first
    /// read, which pays for them. Their memory is part of
    /// [`Solutions::memory`].
    #[must_use]
    pub fn probe(&self) -> Probe<'_> {
        Probe {
            held: self,
            readers: None,
        }
    }

    /// The values of a variable, one for each solution.
    pub(crate) fn column(&self, variable: u32) -> Option<&[u32]> {
        let place = usize::try_from(variable).ok()?;
        self.values.get(place)?.as_deref()
    }

    /// Extends each solution by each row of the runs that the pattern
    /// reads under it.
    ///
    /// A constant reads its id. A variable that has a value reads that
    /// value, and a variable without one takes the id at its position.
    /// The result lists, for each solution in order, the rows of each run
    /// in order. A run of another arity than the pattern has no such row,
    /// and a pattern that names a variable the solutions are not over
    /// reads no row.
    ///
    /// The join pays one step per entry of its run list, pattern roles,
    /// first variable positions, search buffers and result column lists.
    /// It reserves the work and holds the memory of each group before
    /// allocation, even when there is no matching run.
    ///
    /// Row traffic costs the lines each search of a run brings in, the lines of
    /// the solutions it reads, the lines of the rows it reads from the
    /// runs, the lines of the positions of the rows it finds, written once
    /// and read once, and the lines of the result it writes. It holds one of
    /// [`Quantity::Joins`] for each row it finds, and where it tests rows one
    /// by one, for each row it tests in place of those it finds.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn extend<A: Account + ?Sized>(
        &self,
        pattern: &[Slot<u32>],
        runs: &[&Run],
        account: &mut A,
    ) -> Result<Self, A::Stop> {
        let mut scratch = Scratch::default();
        let result = self.joined(pattern, runs, &mut scratch, account);
        scratch.end(account);
        result
    }

    fn joined<A: Account + ?Sized>(
        &self,
        pattern: &[Slot<u32>],
        runs: &[&Run],
        scratch: &mut Scratch,
        account: &mut A,
    ) -> Result<Self, A::Stop> {
        // One list of candidate runs, one role per pattern slot and the
        // first position of each variable, including unbound variables.
        let variables = self.values.len() as u64;
        let setup = variables.saturating_add(pattern.len() as u64);
        account.spend(setup.saturating_add(runs.len() as u64))?;
        let listed = bytes_of::<&Run>(runs.len());
        let named = bytes_of::<(Role, u32)>(pattern.len());
        let firsts = bytes_of::<Option<usize>>(self.values.len());
        scratch.hold(listed.saturating_add(named).saturating_add(firsts), account)?;
        let fits = |run: &&Run| !run.is_empty() && run.arity() == pattern.len();
        let mut read = Vec::with_capacity(runs.len());
        read.extend(runs.iter().copied().filter(fits));
        let runs: Vec<&Run> = read;
        let roles = self.roles(pattern);
        let roles = roles.filter(|_| !runs.is_empty() && self.len > 0);
        let Some(roles) = roles else {
            let start = Self::start(self.values.len(), account)?;
            return Ok(Self { len: 0, ..start });
        };
        let prefix = roles.iter().take_while(|role| role.fixed()).count();
        let step = Step {
            held: self,
            roles,
            prefix,
            runs,
        };
        let found = step.find(scratch, account)?;
        step.build(&found, account)
    }

    /// What each position of a pattern does under these solutions, or
    /// `None` when the pattern names a variable beyond their width.
    fn roles(&self, pattern: &[Slot<u32>]) -> Option<Vec<Role>> {
        let mut first: Vec<Option<usize>> = vec![None; self.values.len()];
        let mut roles = Vec::with_capacity(pattern.len());
        for (position, slot) in pattern.iter().enumerate() {
            roles.push(match *slot {
                Slot::Constant(value) => Role::Constant(value),
                Slot::Variable(variable) => {
                    let variable = usize::try_from(variable).ok()?;
                    let bound = self.values.get(variable)?.is_some();
                    let seen = first.get_mut(variable)?;
                    match (bound, *seen) {
                        (true, _) => Role::Bound(variable),
                        (false, Some(earlier)) => Role::Same(earlier),
                        (false, None) => {
                            *seen = Some(position);
                            Role::Free(variable)
                        }
                    }
                }
            });
        }
        Some(roles)
    }
}

/// The bytes of the lists that some variables and literals take in
/// solutions, with the readers of a probe.
const fn table(variables: usize, literals: usize) -> u64 {
    let values = bytes_of::<(Option<Vec<u32>>, Reader)>(variables);
    values.saturating_add(bytes_of::<(Vec<u64>, Reader)>(literals))
}

/// A list with room for some entries, whose memory is held. The account
/// refuses more than an address space holds, so the number is one of a list.
fn room<T>(entries: u64) -> Vec<T> {
    Vec::with_capacity(usize::try_from(entries).unwrap_or(usize::MAX))
}

/// One step of a join: the solutions it extends, what each position of
/// the pattern does and the runs it reads.
struct Step<'a> {
    held: &'a Solutions,
    roles: Vec<Role>,
    /// The leading positions whose ids are known before a row is read.
    prefix: usize,
    runs: Vec<&'a Run>,
}

/// The rows a step found.
struct Found {
    /// For each solution and then each run, the rows the solution reads:
    /// positions of the run, or places in `picked` when rows are compared
    /// one by one.
    bounds: Vec<(u64, u64)>,
    /// The positions of the rows that passed a comparison row by row.
    picked: Option<Vec<u64>>,
    /// The number of rows in all.
    total: u64,
    /// The steps of reading those rows from the runs.
    reads: u64,
}

impl Step<'_> {
    /// The id a known position holds in one solution.
    fn known(&self, role: Role, at: usize) -> Option<u32> {
        match role {
            Role::Constant(value) => Some(value),
            Role::Bound(variable) => {
                let column = self.held.values.get(variable)?.as_ref()?;
                column.get(at).copied()
            }
            Role::Free(_) | Role::Same(_) => None,
        }
    }

    /// The positions that give a variable its value, each with the
    /// variable.
    fn frees(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let positions = self.roles.iter().enumerate();
        positions.filter_map(|(position, role)| match *role {
            Role::Free(variable) => Some((position, variable)),
            _ => None,
        })
    }

    /// Seeks the rows of each run for each solution. The rows found are held
    /// as memory in `scratch`.
    fn find<A: Account + ?Sized>(
        &self,
        scratch: &mut Scratch,
        account: &mut A,
    ) -> Result<Found, A::Stop> {
        let len = self.held.len as u64;
        let slots = len.saturating_mul(self.runs.len() as u64);
        let bound = self
            .roles
            .iter()
            .filter(|role| matches!(role, Role::Bound(_)));
        account
            .spend(bound.count() as u64 * lines(4 * len) + lines(BOUNDS.saturating_mul(slots)))?;
        let sifted = self
            .roles
            .iter()
            .skip(self.prefix)
            .any(|role| !matches!(role, Role::Free(_)));
        let width = self.roles.len() + 1;
        // A seek per run with a key, spans and readers, then one reader
        // per column including the annotation. The prefix key is shared.
        let seek = 1_u64.saturating_add(3_u64.saturating_mul(self.roles.len() as u64));
        let per_run = seek.saturating_add(width as u64);
        let buffers = per_run.saturating_mul(self.runs.len() as u64);
        account.spend(buffers.saturating_add(self.prefix as u64))?;
        let probed = bytes_of::<(Reader, u32)>(width).saturating_mul(self.runs.len() as u64);
        let sought = seeking(self.roles.len()).saturating_mul(self.runs.len() as u64);
        scratch.hold(probed.saturating_add(sought), account)?;
        scratch.hold(BOUNDS.saturating_mul(slots), account)?;
        let mut found = Found {
            bounds: room(slots),
            picked: sifted.then(Vec::new),
            total: 0,
            reads: 0,
        };
        let mut seeks: Vec<Seek<'_>> = self.runs.iter().copied().map(Seek::new).collect();
        let mut readers = vec![Reader::new(); self.runs.len() * width];
        let mut key = vec![0; self.prefix];
        for at in 0..self.held.len {
            for (slot, &role) in key.iter_mut().zip(&self.roles) {
                *slot = self.known(role, at).unwrap_or(u32::MAX);
            }
            let scopes = self
                .runs
                .iter()
                .zip(&mut seeks)
                .zip(readers.chunks_exact_mut(width));
            for ((run, seek), readers) in scopes {
                let span = seek.range(&key, account)?;
                let span = if let Some(picked) = &mut found.picked {
                    let picked = (picked, &mut *scratch);
                    self.sift(run, at, span, picked, readers, account)?
                } else {
                    // The rows found stay counted when a later search stops.
                    account.hold(Quantity::Joins, span.1 - span.0)?;
                    span
                };
                found.reads += self.reads(run, span, found.picked.as_deref(), readers);
                found.total += span.1 - span.0;
                found.bounds.push(span);
            }
        }
        Ok(found)
    }

    /// Compares the rows of a span one by one under one solution, appends
    /// the positions of those the pattern reads to `picked`, and returns
    /// the places it appended. It spends a pass over the span of every
    /// column it compares, and the lines `picked` grows onto, once for
    /// writing them and once for reading them. The positions are appended
    /// before their lines are spent: they take at most eight bytes for
    /// each row of the span, and the pass over the span is spent first.
    fn sift<A: Account + ?Sized>(
        &self,
        run: &Run,
        at: usize,
        (low, high): (u64, u64),
        (picked, scratch): (&mut Vec<u64>, &mut Scratch),
        readers: &mut [Reader],
        account: &mut A,
    ) -> Result<(u64, u64), A::Stop> {
        let compared = self.roles.iter().enumerate().skip(self.prefix);
        let mut steps = 0;
        for (position, role) in compared.clone() {
            let other = match *role {
                Role::Free(_) => continue,
                Role::Same(earlier) => Some(earlier),
                Role::Constant(_) | Role::Bound(_) => None,
            };
            for place in [Some(position), other].into_iter().flatten() {
                let column = run.column(place).zip(readers.get_mut(place));
                steps += column.map_or(0, |(column, reader)| column.pass(low, high, reader));
            }
        }
        if steps > 0 {
            account.spend(steps)?;
        }
        account.hold(Quantity::Joins, high.saturating_sub(low))?;
        let start = picked.len() as u64;
        let held = |position: usize, row: u64| {
            let column = run.column(position);
            column.and_then(|column| column.get(row)).map(id)
        };
        for row in low..high {
            let agrees = |(position, role): (usize, &Role)| {
                let wanted = match *role {
                    Role::Free(_) => return true,
                    Role::Same(earlier) => held(earlier, row),
                    known => self.known(known, at),
                };
                wanted.is_some() && held(position, row) == wanted
            };
            if compared.clone().all(agrees) {
                scratch.grow(picked, 1, account)?;
                picked.push(row);
            }
        }
        let end = picked.len() as u64;
        let steps = 2 * (lines(8 * end) - lines(8 * start));
        if steps > 0 {
            account.spend(steps)?;
        }
        Ok((start, end))
    }

    /// The steps of reading the rows one solution takes from one run: the
    /// columns that give a variable its value, and the annotations.
    fn reads(
        &self,
        run: &Run,
        (low, high): (u64, u64),
        picked: Option<&[u64]>,
        readers: &mut [Reader],
    ) -> u64 {
        let frees = self.frees().map(|(position, _)| position);
        let columns = frees.filter_map(|position| Some((position, run.column(position)?)));
        let columns = columns.chain([(self.roles.len(), run.notes())]);
        let mut steps = 0;
        for (place, column) in columns {
            let Some(reader) = readers.get_mut(place) else {
                continue;
            };
            let Some(picked) = picked else {
                steps += column.pass(low, high, reader);
                continue;
            };
            let places = usize::try_from(low).ok().zip(usize::try_from(high).ok());
            let rows = places.and_then(|(low, high)| picked.get(low..high));
            for &row in rows.unwrap_or(&[]) {
                steps += column.pass(row, row + 1, reader);
            }
        }
        steps
    }

    /// Spends the work of writing the result and writes it.
    fn build<A: Account + ?Sized>(
        &self,
        found: &Found,
        account: &mut A,
    ) -> Result<Solutions, A::Stop> {
        let held = self.held;
        let len = held.len as u64;
        let carried = held.values.iter().flatten().count() as u64;
        let literals = held.facts.len() as u64;
        let fresh = self.frees().count() as u64;
        let read = carried * lines(4 * len) + literals * lines(8 * len);
        let written =
            (carried + fresh) * lines(4 * found.total) + (literals + 1) * lines(8 * found.total);
        account.spend(lines(BOUNDS * found.bounds.len() as u64) + found.reads + read + written)?;
        // The column lists have the width of the rule even with no rows.
        account.spend((held.values.len() as u64).saturating_add(literals + 1))?;
        let listed = table(held.values.len(), held.facts.len() + 1);
        let entries = 4 * (carried + fresh) + 8 * (literals + 1);
        let columns = entries.saturating_mul(found.total);
        account.hold(Quantity::Memory, listed.saturating_add(columns))?;
        let opened = |column: &Option<Vec<u32>>| column.as_ref().map(|_| room(found.total));
        let mut values: Vec<Option<Vec<u32>>> = held.values.iter().map(opened).collect();
        for (_, variable) in self.frees() {
            if let Some(column) = values.get_mut(variable) {
                *column = Some(room(found.total));
            }
        }
        let mut facts: Vec<Vec<u64>> = Vec::with_capacity(held.facts.len() + 1);
        facts.resize_with(held.facts.len() + 1, || room(found.total));
        for (at, spans) in found.bounds.chunks_exact(self.runs.len()).enumerate() {
            // The rows of one solution are some of all the rows, whose lists
            // have their room.
            let rows = spans.iter().map(|(low, high)| high - low);
            let count = rows.fold(0, |sum, rows| {
                sum + usize::try_from(rows).unwrap_or(usize::MAX)
            });
            for (out, column) in values.iter_mut().zip(&held.values) {
                let value = column.as_ref().and_then(|column| column.get(at));
                if let Some((out, &value)) = out.as_mut().zip(value) {
                    out.extend(iter::repeat_n(value, count));
                }
            }
            for (out, column) in facts.iter_mut().zip(&held.facts) {
                out.extend(
                    column
                        .get(at)
                        .into_iter()
                        .flat_map(|&fact| iter::repeat_n(fact, count)),
                );
            }
            for (run, &span) in self.runs.iter().zip(spans) {
                self.take(
                    run,
                    span,
                    found.picked.as_deref(),
                    &mut values,
                    facts.last_mut(),
                );
            }
        }
        Ok(Solutions {
            len: facts.last().map_or(0, Vec::len),
            values,
            facts,
            ordered: held.ordered && self.runs.len() <= 1,
        })
    }

    /// Appends what the rows one solution takes from one run give: a
    /// value for each variable they bind, and their annotations.
    fn take(
        &self,
        run: &Run,
        (low, high): (u64, u64),
        picked: Option<&[u64]>,
        values: &mut [Option<Vec<u32>>],
        facts: Option<&mut Vec<u64>>,
    ) {
        let places = usize::try_from(low).ok().zip(usize::try_from(high).ok());
        let rows = picked.map(|picked| places.and_then(|(low, high)| picked.get(low..high)));
        for (position, variable) in self.frees() {
            let out = values.get_mut(variable).and_then(Option::as_mut);
            let Some((out, column)) = out.zip(run.column(position)) else {
                continue;
            };
            match rows {
                None => column.copy(low, high, out, id),
                Some(rows) => {
                    let rows = rows.unwrap_or(&[]).iter();
                    out.extend(rows.filter_map(|&row| column.get(row)).map(id));
                }
            }
        }
        let Some(out) = facts else {
            return;
        };
        match rows {
            None => run.notes().copy(low, high, out, convert::identity),
            Some(rows) => {
                let rows = rows.unwrap_or(&[]).iter();
                out.extend(rows.filter_map(|&row| run.notes().get(row)));
            }
        }
    }
}

/// A reader of single solutions.
///
/// The first read spends one step per variable and per literal before it
/// takes the lists that remember their lines. A probe that is never read
/// spends nothing.
///
/// A read spends one step, or none when the read before it of the same
/// variable or literal brought in the same line. A refused charge
/// buys nothing: another try owes the lists or the line it was refused.
#[derive(Debug)]
pub struct Probe<'a> {
    held: &'a Solutions,
    /// The readers of the columns, from the first read on.
    readers: Option<Readers>,
}

/// One reader for each column of some solutions.
#[derive(Debug)]
struct Readers {
    values: Vec<Reader>,
    facts: Vec<Reader>,
}

/// Reads one place of one column of elements of one width for a reader.
/// The reader moves to the line of the place once the line is paid for.
fn read<T: Copy, A: Account + ?Sized>(
    column: Option<(&[T], &mut Reader)>,
    at: u64,
    width: u64,
    account: &mut A,
) -> Result<Option<T>, A::Stop> {
    let Some((column, reader)) = column else {
        return Ok(None);
    };
    let place = usize::try_from(at).ok();
    let Some(&value) = place.and_then(|place| column.get(place)) else {
        return Ok(None);
    };
    let mut moved = *reader;
    if moved.touch(line(at, width)) > 0 {
        account.spend(1)?;
        *reader = moved;
    }
    Ok(Some(value))
}

impl Probe<'_> {
    /// The readers of the columns. The first call reserves the width of
    /// both lists at once and then takes them. A refused call takes
    /// neither, and the next one reserves again.
    fn readers<A: Account + ?Sized>(&mut self, account: &mut A) -> Result<&mut Readers, A::Stop> {
        match &mut self.readers {
            Some(readers) => Ok(readers),
            unopened => {
                let (values, facts) = (self.held.values.len(), self.held.facts.len());
                account.spend((values as u64).saturating_add(facts as u64))?;
                Ok(unopened.insert(Readers {
                    values: vec![Reader::new(); values],
                    facts: vec![Reader::new(); facts],
                }))
            }
        }
    }

    /// The value of a variable in the solution at a place, or `None` when
    /// no literal has bound the variable or there is no such solution.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn value<A: Account + ?Sized>(
        &mut self,
        variable: u32,
        at: u64,
        account: &mut A,
    ) -> Result<Option<u32>, A::Stop> {
        let held = self.held;
        let place = usize::try_from(variable).ok();
        let column = place.and_then(|place| held.values.get(place)?.as_deref());
        let readers = self.readers(account)?;
        let reader = place.and_then(|place| readers.values.get_mut(place));
        read(column.zip(reader), at, 4, account)
    }

    /// The annotation of the row a literal reads in the solution at a
    /// place, or `None` when there is no such literal or solution.
    ///
    /// # Errors
    ///
    /// Returns the first stop of the account.
    pub fn fact<A: Account + ?Sized>(
        &mut self,
        literal: usize,
        at: u64,
        account: &mut A,
    ) -> Result<Option<u64>, A::Stop> {
        let column = self.held.facts.get(literal).map(Vec::as_slice);
        let readers = self.readers(account)?;
        read(column.zip(readers.facts.get_mut(literal)), at, 8, account)
    }
}
