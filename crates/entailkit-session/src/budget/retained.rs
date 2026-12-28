// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The memory that an investigation keeps outside its leases.

use alloc::sync::Arc;
use core::sync::atomic::Ordering;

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

    /// Ends the statement and leaves the bytes on the budget.
    pub(super) fn end(mut self) -> u64 {
        let stated = core::mem::take(&mut self.bytes);
        self.pool.retained.fetch_sub(stated, Ordering::AcqRel);
        stated
    }

    /// States the bytes of another on the same budget with these, for one
    /// value that took in the other. One of another budget is dropped.
    pub fn join(&mut self, mut other: Self) {
        if other.of(&self.pool) {
            self.bytes += core::mem::take(&mut other.bytes);
        }
    }

    /// The bytes stated.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }
}

impl Clone for Retained {
    fn clone(&self) -> Self {
        let sum = |held: u64| held.checked_add(self.bytes);
        // What the budget cannot count is not stated, so a drop takes away
        // what was added and nothing else.
        let bytes = match exchange(&self.pool.memory, sum) {
            Ok(held) => {
                self.pool.peak.fetch_max(held, Ordering::AcqRel);
                self.bytes
            }
            Err(_) => 0,
        };
        Self::holding(&self.pool, bytes)
    }
}

impl Drop for Retained {
    fn drop(&mut self) {
        self.pool.give_back(self.bytes);
        self.pool.retained.fetch_sub(self.bytes, Ordering::AcqRel);
    }
}

impl PartialEq for Retained {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes && self.of(&other.pool)
    }
}

impl Eq for Retained {}
