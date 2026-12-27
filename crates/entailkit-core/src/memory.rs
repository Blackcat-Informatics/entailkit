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
/// of it at once. An operation that stops gives nothing back: the stop ends
/// the account it was held in.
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

    use super::{Scratch, bytes_of, grow, map_bytes};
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
}
