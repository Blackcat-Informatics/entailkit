// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Sizes of the memory that values request, and the growth of a list under
//! an account.
//!
//! A value counts at the bytes it requests: the capacity of each list times
//! the size of an entry, with what the entries box. Nothing here measures an
//! allocator, so its own use and its fragments are not counted.

use alloc::vec::Vec;
use core::mem::size_of;

use crate::account::{Account, Quantity};

/// The least entries that a list grows to.
const LEAST: usize = 4;

/// The bytes that a list of some entries requests.
#[must_use]
pub const fn bytes_of<T>(entries: usize) -> u64 {
    (entries as u64).saturating_mul(size_of::<T>() as u64)
}

/// The sum of some lengths, or `None` when a count of the width of `W` does
/// not hold it. A list that several entries share counts once for each, so
/// the sum can pass the number of entries that fit in memory.
#[must_use]
pub fn total<W: TryFrom<u64>>(lengths: impl IntoIterator<Item = usize>) -> Option<W> {
    let mut lengths = lengths.into_iter().map(|length| length as u64);
    W::try_from(lengths.try_fold(0, u64::checked_add)?).ok()
}

/// The most bytes that an ordered map or set of some entries requests for
/// its nodes. `T` is a key with its value.
///
/// A node of the map holds at most eleven entries, and every node but the
/// first holds at least five. An inner node also names at most twelve
/// others.
#[must_use]
pub const fn map_bytes<T>(entries: usize) -> u64 {
    if entries == 0 {
        return 0;
    }
    let entry = size_of::<T>() as u64;
    let first = entry.saturating_mul(11).saturating_add(112);
    let each = entry.saturating_mul(5).div_ceil(2).saturating_add(24);
    first.saturating_add(each.saturating_mul(entries as u64))
}

/// The most bytes that a map or a set of some entries requests more when it
/// takes in others, as [`map_bytes`] counts it.
#[must_use]
pub const fn entered<T>(entries: usize, more: usize) -> u64 {
    let after = map_bytes::<T>(entries.saturating_add(more));
    after.saturating_sub(map_bytes::<T>(entries))
}

/// The first allocation of a list that grows by individual pushes.
const fn minimum<T>() -> usize {
    if size_of::<T>() == 1 { 8 } else { LEAST }
}

/// The most bytes that a list requests beyond its capacity while it grows by
/// one entry at a time to some entries.
pub(crate) const fn regrown<T>(capacity: usize, needed: usize) -> u64 {
    if needed <= capacity {
        return 0;
    }
    let (mut left, mut next) = (0, capacity.saturating_mul(2));
    let first = minimum::<T>();
    if next < first {
        next = first;
    }
    while next < needed {
        left = next;
        next = next.saturating_mul(2);
    }
    bytes_of::<T>(next).saturating_add(bytes_of::<T>(left))
}

/// The most bytes that collecting some entries into an ordered map or set
/// requests: a list of them as it grows, the room that their sort takes, and
/// the nodes. Entries that repeat a key count too.
#[must_use]
pub const fn gather_bytes<T>(entries: usize) -> u64 {
    let listed = lists_bytes::<T>(1, entries).saturating_add(bytes_of::<T>(entries));
    listed.saturating_add(map_bytes::<T>(entries))
}

/// Lists some entries in a list that requests its full length at once.
///
/// # Errors
///
/// Returns the first error of an entry.
pub fn listed<T, E>(entries: impl ExactSizeIterator<Item = Result<T, E>>) -> Result<Vec<T>, E> {
    let mut list = Vec::with_capacity(entries.len());
    for entry in entries {
        list.push(entry?);
    }
    Ok(list)
}

/// The most bytes that some lists request together while each grows by one
/// entry at a time to its part of some entries.
///
/// A list starts at up to four entries, or eight for bytes, and doubles.
/// Its old space stays held until its entries have moved.
#[must_use]
pub const fn lists_bytes<T>(lists: usize, entries: usize) -> u64 {
    let first = bytes_of::<T>(minimum::<T>()).saturating_mul(lists as u64);
    first.saturating_add(bytes_of::<T>(entries).saturating_mul(3))
}

/// Makes room for some more entries of a list, at least doubling it.
///
/// The new space is held before it is requested, and the old space is given
/// back after the entries have moved, so both are held during the move. A
/// list that has the room is left as it is.
///
/// # Errors
///
/// Returns the stop of the account. The list is then as it was.
pub fn grow<T, A: Account + ?Sized>(
    list: &mut Vec<T>,
    more: usize,
    account: &mut A,
) -> Result<(), A::Stop> {
    let (needed, before) = (list.len().saturating_add(more), list.capacity());
    if needed <= before {
        return Ok(());
    }
    let capacity = needed.max(before.saturating_mul(2)).max(LEAST);
    account.hold(Quantity::Memory, bytes_of::<T>(capacity))?;
    list.reserve_exact(capacity - list.len());
    if list.capacity() > capacity {
        let beyond = list.capacity() - capacity;
        account.hold(Quantity::Memory, bytes_of::<T>(beyond))?;
    }
    if before > 0 {
        account.release(Quantity::Memory, bytes_of::<T>(before));
    }
    Ok(())
}

/// The memory of what one operation needs until it ends.
///
/// It keeps the sum of what it held, so the operation gives back the whole
/// of it at once. The total does not give anything back by itself when an
/// operation stops. An operation whose account goes on ends the total then too.
#[derive(Debug, Default)]
#[must_use]
pub struct Scratch(u64);

impl Scratch {
    /// Holds some bytes until the operation ends.
    ///
    /// # Errors
    ///
    /// Returns the stop of the account.
    pub fn hold<A: Account + ?Sized>(
        &mut self,
        bytes: u64,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        account.hold(Quantity::Memory, bytes)?;
        self.0 = self.0.saturating_add(bytes);
        Ok(())
    }

    /// Holds what a map or a set can request more when it takes in one entry
    /// beside some others, as [`map_bytes`] counts it. `T` is a key with its
    /// value.
    ///
    /// # Errors
    ///
    /// Returns the stop of the account.
    pub fn enter<T, A: Account + ?Sized>(
        &mut self,
        entries: usize,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        self.hold(entered::<T>(entries, 1), account)
    }

    /// Makes room in a list as [`grow`] does, and holds the space of the
    /// list until the operation ends.
    ///
    /// # Errors
    ///
    /// Returns the stop of the account.
    pub fn grow<T, A: Account + ?Sized>(
        &mut self,
        list: &mut Vec<T>,
        more: usize,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        let before = bytes_of::<T>(list.capacity());
        grow(list, more, account)?;
        let after = bytes_of::<T>(list.capacity());
        self.0 = self.0.saturating_add(after).saturating_sub(before);
        Ok(())
    }

    /// What is held so far.
    #[must_use]
    pub const fn held(&self) -> u64 {
        self.0
    }

    /// Gives back everything that was held after the total was `mark`.
    pub fn rewind<A: Account + ?Sized>(&mut self, mark: u64, account: &mut A) {
        let later = self.0.saturating_sub(mark);
        if later > 0 {
            account.release(Quantity::Memory, later);
        }
        self.0 = self.0.min(mark);
    }

    /// Ends the total after `mark` for a value that is returned: its bytes
    /// stay held outside this total, and the rest is given back. The bytes
    /// are at most those that were held after the mark.
    pub fn keep<A: Account + ?Sized>(&mut self, mark: u64, bytes: u64, account: &mut A) {
        self.rewind(mark.saturating_add(bytes), account);
        self.0 = self.0.min(mark);
    }

    /// Gives back what was held.
    pub fn end<A: Account + ?Sized>(self, account: &mut A) {
        if self.0 > 0 {
            account.release(Quantity::Memory, self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{
        Scratch, bytes_of, entered, gather_bytes, grow, lists_bytes, map_bytes, regrown, total,
    };
    use crate::account::{Account, Amounts, Levels, Quantity};
    use crate::diagnostic::Bound;

    struct Held(Levels);

    impl Account for Held {
        type Stop = Bound;

        fn spend(&mut self, _: u64) -> Result<(), Bound> {
            Ok(())
        }

        fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Bound> {
            self.0.hold(quantity, amount)
        }

        fn release(&mut self, quantity: Quantity, amount: u64) {
            self.0.release(quantity, amount);
        }
    }

    fn capped(memory: u64) -> Held {
        let ceilings = Amounts::UNBOUNDED.with(Quantity::Memory, memory);
        Held(Levels::new(ceilings))
    }

    /// BOUNDARY: a sum that passes the width of a count is none and not the
    /// small number that is left when it wraps. A width of 32 bits is that of
    /// a length under WebAssembly.
    #[test]
    fn a_sum_of_lengths_beyond_the_width_of_a_count_is_none() {
        let head = 1 << 16;
        let shared = |times: usize| core::iter::repeat_n(head, times);
        assert_eq!(total::<u32>(shared(65_535)), Some(65_535 << 16));
        assert_eq!(total::<u32>(shared(65_536)), None);
        assert_eq!(total::<u64>(shared(65_536)), Some(1 << 32));
        #[cfg(target_pointer_width = "64")]
        assert_eq!(total::<u64>([usize::MAX, 1]), None);
    }

    /// BOUNDARY: a list that grows holds its old and its new space together,
    /// and its new space alone after the move. A ceiling one byte below the
    /// two leaves the list and the level as they were.
    #[test]
    fn a_growing_list_holds_both_spaces_during_the_move() {
        for (ceiling, grows) in [(4 * 8 + 8 * 8 - 1, false), (4 * 8 + 8 * 8, true)] {
            let mut account = capped(ceiling);
            let mut list: Vec<u64> = Vec::new();
            for value in 0..4 {
                grow(&mut list, 1, &mut account).expect("four entries fit");
                list.push(value);
            }
            assert_eq!(account.0.held().of(Quantity::Memory), 32);
            assert_eq!(grow(&mut list, 1, &mut account).is_ok(), grows);
            let capacity = if grows { 8 } else { 4 };
            assert_eq!(list.capacity(), capacity);
            assert_eq!(
                account.0.held().of(Quantity::Memory),
                bytes_of::<u64>(capacity)
            );
        }
    }

    /// INVARIANT: an operation gives back what it held and no more, its
    /// lists at their last size.
    #[test]
    fn an_operation_gives_back_all_that_it_held() {
        let mut account = capped(u64::MAX);
        account.hold(Quantity::Memory, 7).expect("no ceiling");
        let (mut scratch, mut list) = (Scratch::default(), Vec::<u32>::new());
        scratch.hold(100, &mut account).expect("no ceiling");
        for value in 0..100 {
            scratch
                .grow(&mut list, 1, &mut account)
                .expect("no ceiling");
            list.push(value);
        }
        let held = 7 + 100 + bytes_of::<u32>(list.capacity());
        assert_eq!(account.0.held().of(Quantity::Memory), held);
        scratch.end(&mut account);
        assert_eq!(account.0.held().of(Quantity::Memory), 7);
        assert_eq!(map_bytes::<u64>(0), 0);
    }

    /// BOUNDARY: a value that is returned stays held at its size when the
    /// total goes back to a mark, and what was held before the mark stays in
    /// the total.
    #[test]
    fn a_returned_value_stays_held_beside_the_total() {
        let mut account = capped(u64::MAX);
        let mut scratch = Scratch::default();
        scratch.hold(10, &mut account).expect("no ceiling");
        let mark = scratch.held();
        scratch.hold(100, &mut account).expect("no ceiling");
        scratch.keep(mark, 30, &mut account);
        assert_eq!(
            (scratch.held(), account.0.held().of(Quantity::Memory)),
            (10, 40)
        );
        scratch
            .enter::<u64, _>(3, &mut account)
            .expect("no ceiling");
        scratch.rewind(mark, &mut account);
        scratch.end(&mut account);
        assert_eq!(account.0.held().of(Quantity::Memory), 30);
    }

    /// BOUNDARY: the bounds on what grows by one entry at a time hold at each
    /// size around a doubling: the space of a list with the space it leaves,
    /// and the entries of a map one after another.
    #[test]
    fn the_bounds_cover_each_step_of_a_growth() {
        for entries in 0..40_usize {
            let mut arena = crate::Arena::<u8>::new();
            let room = arena.room(entries);
            for _ in 0..entries {
                arena.push(0).unwrap();
                assert!(arena.memory() <= room);
            }
            let mut list: Vec<u64> = Vec::new();
            let (mut left, mut most) = (0, 0);
            for value in 0..entries as u64 {
                let before = list.capacity();
                list.push(value);
                if list.capacity() > before {
                    left = before;
                }
                most = most.max(bytes_of::<u64>(left + list.capacity()));
            }
            assert!(most <= regrown::<u64>(0, entries));
            assert!(regrown::<u64>(0, entries) <= lists_bytes::<u64>(1, entries));
            assert_eq!(regrown::<u64>(list.capacity(), entries), 0);
            let entered = (0..entries)
                .map(|held| entered::<u64>(held, 1))
                .sum::<u64>();
            assert_eq!(entered, map_bytes::<u64>(entries));
            assert!(gather_bytes::<u64>(entries) >= map_bytes::<u64>(entries) + most);
        }
    }
}
