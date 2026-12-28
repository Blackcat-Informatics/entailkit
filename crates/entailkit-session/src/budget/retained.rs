// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The memory that an investigation keeps outside its leases.

use alloc::sync::Arc;
use core::sync::atomic::{AtomicU64, Ordering};

use super::Pool;

/// The normal count fits in one atomic word. Only a clone can take the
/// count beyond it. In that case the visible word stays above any grant
/// while the two other words keep the exact sum for subsequent drops.
/// Each charge fits in a u64 and each owner holds a reference to the pool,
/// so their sum fits in a u128 even on a host with 64-bit addresses.
#[derive(Debug, Default)]
pub(super) struct Bytes {
    pub(super) visible: AtomicU64,
    low: AtomicU64,
    high: AtomicU64,
}

const BUSY: u64 = u64::MAX - 1;
const WIDE: u64 = u64::MAX;

impl Bytes {
    pub(super) fn total(&self) -> u64 {
        let count = self.visible.load(Ordering::Acquire);
        if count < BUSY { count } else { self.add(0) }
    }

    fn add(&self, bytes: u64) -> u64 {
        self.change(|held| held.checked_add(u128::from(bytes)))
    }

    pub(super) fn remove(&self, bytes: u64) {
        self.change(|held| held.checked_sub(u128::from(bytes)));
    }

    /// A grant touches only the visible word and refuses both markers.
    /// Claim that word while changing a wide sum. Publish it last, also
    /// when a drop brings the sum back into one word.
    fn change(&self, update: impl Fn(u128) -> Option<u128>) -> u64 {
        loop {
            let seen = self.visible.load(Ordering::Acquire);
            if seen == BUSY {
                core::hint::spin_loop();
                continue;
            }
            let replace = |new| {
                self.visible
                    .compare_exchange_weak(seen, new, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            };
            if seen < BUSY {
                let changed = update(u128::from(seen));
                if let Some(sum) = changed.and_then(|sum| u64::try_from(sum).ok())
                    && sum < BUSY
                {
                    if replace(sum) {
                        return sum;
                    }
                    continue;
                }
            }
            if !replace(BUSY) {
                continue;
            }
            let held = if seen == WIDE {
                let high = u128::from(self.high.load(Ordering::Relaxed));
                let low = u128::from(self.low.load(Ordering::Relaxed));
                (high << 64) | low
            } else {
                u128::from(seen)
            };
            let Some(sum) = update(held) else {
                self.visible.store(seen, Ordering::Release);
                unreachable!("the budget holds each charge until its owner releases it");
            };
            let reported = u64::try_from(sum).unwrap_or(u64::MAX);
            if reported < BUSY {
                self.visible.store(reported, Ordering::Release);
            } else {
                let bytes = sum.to_le_bytes();
                let (low, high) = bytes.split_at(8);
                let (Ok(low), Ok(high)) = (low.try_into(), high.try_into()) else {
                    unreachable!("each half of a u128 has eight bytes");
                };
                self.low.store(u64::from_le_bytes(low), Ordering::Relaxed);
                self.high.store(u64::from_le_bytes(high), Ordering::Relaxed);
                self.visible.store(WIDE, Ordering::Release);
            }
            return reported;
        }
    }
}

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
        pool.retained.add(bytes);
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
        self.pool.retained.remove(stated);
        stated
    }

    /// Takes bytes the same budget holds in a lease. Every byte here
    /// entered under the ceiling. A clone makes a separate statement and
    /// can never increase the size of this one.
    pub(super) fn extend(&mut self, bytes: u64) {
        self.bytes += bytes;
        self.pool.retained.add(bytes);
    }

    /// The bytes stated.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }
}

impl Clone for Retained {
    fn clone(&self) -> Self {
        let held = self.pool.memory.add(self.bytes);
        self.pool.peak.fetch_max(held, Ordering::AcqRel);
        Self::holding(&self.pool, self.bytes)
    }
}

impl Drop for Retained {
    fn drop(&mut self) {
        self.pool.give_back(self.bytes);
        self.pool.retained.remove(self.bytes);
    }
}

impl PartialEq for Retained {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes && self.of(&other.pool)
    }
}

impl Eq for Retained {}
