// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The memory that an investigation keeps outside its leases.

use alloc::sync::Arc;
use core::sync::atomic::Ordering;

use entailkit_core::Quantity;
use entailkit_evidence::Stop;

use super::Pool;

/// The memory of a value that outlives its lease. The budget holds these
/// bytes until the value is dropped or a lease takes them over.
///
/// Two are equal when they state the same bytes on one budget.
#[derive(Debug)]
pub struct Retained {
    pool: Arc<Pool>,
    bytes: u64,
}

impl Retained {
    /// Reserves bytes before the caller makes the value.
    pub(super) fn reserve(pool: &Arc<Pool>, bytes: u64) -> Result<Self, Stop> {
        let sum = pool.take(&pool.memory, Quantity::Memory, bytes)?;
        pool.peak.fetch_max(sum, Ordering::AcqRel);
        Ok(Self::holding(pool, bytes))
    }

    /// Reserves a second copy of this value on the same budget.
    ///
    /// # Errors
    ///
    /// Returns [`Stop::BudgetExhausted`] without changing the budget when
    /// the copy would exceed its memory ceiling.
    pub fn try_clone(&self) -> Result<Self, Stop> {
        Self::reserve(&self.pool, self.bytes)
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

    /// Ends the statement and leaves the bytes on the budget.
    pub(super) fn end(mut self) -> u64 {
        let stated = core::mem::take(&mut self.bytes);
        self.pool.retained.fetch_sub(stated, Ordering::AcqRel);
        stated
    }

    /// Takes bytes the same budget holds in a lease. Every byte here
    /// entered under the ceiling. A clone makes a separate statement and
    /// can never increase the size of this one.
    pub(super) fn extend(&mut self, bytes: u64) {
        self.bytes += bytes;
        self.pool.retained.fetch_add(bytes, Ordering::AcqRel);
    }

    /// The bytes stated.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }
}

impl Drop for Retained {
    fn drop(&mut self) {
        // Remove the subtotal before another lease can reuse the bytes.
        self.pool.retained.fetch_sub(self.bytes, Ordering::AcqRel);
        self.pool.give_back(self.bytes);
    }
}

impl PartialEq for Retained {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes && self.of(&other.pool)
    }
}

impl Eq for Retained {}
