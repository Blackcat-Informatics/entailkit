// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The memory that an investigation keeps outside its leases.

use alloc::sync::Arc;
use core::convert::Infallible;
use core::sync::atomic::Ordering;

use entailkit_core::{Account, Quantity};

use super::{Pool, exchange};

/// The memory of a value that outlives the lease it was made under, stated
/// on the budget of its investigation for as long as the value exists.
///
/// The value keeps this beside itself. A clone states the same bytes again
/// for the cloned value, and dropping it takes them away. Neither can be
/// refused, so what is retained can pass the memory ceiling, and the next
/// attempt then stops at once.
///
/// Two are equal when they state the same bytes on one budget.
#[derive(Debug)]
pub struct Retained {
    pool: Arc<Pool>,
    bytes: u64,
}

impl Retained {
    pub(super) fn new(pool: &Arc<Pool>) -> Self {
        Self {
            pool: Arc::clone(pool),
            bytes: 0,
        }
    }

    /// States bytes that the budget already holds.
    pub(super) fn holding(pool: &Arc<Pool>, bytes: u64) -> Self {
        pool.retained.fetch_add(bytes, Ordering::AcqRel);
        Self {
            pool: Arc::clone(pool),
            bytes,
        }
    }

    pub(super) fn of(&self, pool: &Arc<Pool>) -> bool {
        Arc::ptr_eq(&self.pool, pool)
    }

    /// Ends the statement and leaves some bytes in its place on the budget.
    pub(super) fn replace(mut self, bytes: u64) {
        let stated = core::mem::take(&mut self.bytes);
        self.pool.retained.fetch_sub(stated, Ordering::AcqRel);
        let next = |held: u64| held.checked_sub(stated)?.checked_add(bytes);
        let replaced = exchange(&self.pool.memory, next);
        debug_assert!(replaced.is_ok(), "the budget holds what is retained");
    }

    /// The bytes stated.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    fn add(&mut self, bytes: u64) {
        let sum = |held: u64| Some(held.saturating_add(bytes));
        if let Ok(held) = exchange(&self.pool.memory, sum) {
            self.pool.peak.fetch_max(held, Ordering::AcqRel);
        }
        self.pool.retained.fetch_add(bytes, Ordering::AcqRel);
        self.bytes = self.bytes.saturating_add(bytes);
    }

    fn take(&mut self, bytes: u64) {
        self.pool.give_back(bytes);
        self.pool.retained.fetch_sub(bytes, Ordering::AcqRel);
        self.bytes = self.bytes.saturating_sub(bytes);
    }
}

/// Counts memory and refuses nothing. The other quantities have no account
/// here.
impl Account for Retained {
    type Stop = Infallible;

    fn spend(&mut self, _: u64) -> Result<(), Infallible> {
        Ok(())
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Infallible> {
        if quantity == Quantity::Memory {
            self.add(amount);
        }
        Ok(())
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        if quantity == Quantity::Memory {
            self.take(amount);
        }
    }
}

impl Clone for Retained {
    fn clone(&self) -> Self {
        let mut clone = Self::new(&self.pool);
        clone.add(self.bytes);
        clone
    }
}

impl Drop for Retained {
    fn drop(&mut self) {
        self.take(self.bytes);
    }
}

impl PartialEq for Retained {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes && self.of(&other.pool)
    }
}

impl Eq for Retained {}
