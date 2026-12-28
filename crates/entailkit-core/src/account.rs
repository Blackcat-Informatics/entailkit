// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The quantities an operation uses besides steps, and the account it
//! reserves all of them from.

use crate::diagnostic::Bound;

/// A quantity with a ceiling of its own, besides the steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Quantity {
    /// Candidate rows compared: a row a join finds or tests against a
    /// pattern, and a row a check tries for a premise. It only grows, over
    /// every attempt of a chain.
    Joins,
    /// Facts held at one time. A fact is one row of one signed relation that
    /// a claim or a rule supports.
    Facts,
    /// The size of the terms stated: the bytes of each name, and four bytes
    /// for the kind of each sort, symbol, variable, type and term and for
    /// each part it names. The label of a created node is a name.
    TermBytes,
    /// The size of the evidence built: eight bytes for each of its entries
    /// and thirty-two for each digest.
    ProofBytes,
    /// Memory requested at one time, in bytes: what the values of the
    /// operation hold, with the space a value is copied to until the copy
    /// ends.
    Memory,
}

impl Quantity {
    /// Every quantity, in the order of the declaration.
    pub const ALL: [Self; 5] = [
        Self::Joins,
        Self::Facts,
        Self::TermBytes,
        Self::ProofBytes,
        Self::Memory,
    ];

    /// The name of the quantity, which is that of its ceiling.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Joins => "joins",
            Self::Facts => "facts",
            Self::TermBytes => "term_bytes",
            Self::ProofBytes => "proof_bytes",
            Self::Memory => "memory",
        }
    }
}

/// The most bytes that one address space of this host holds. A list cannot
/// request more, whatever the ceiling is.
pub const ADDRESSABLE: u64 = addressable(usize::BITS);

/// The greatest length of an allocation, in bytes, for an address of some
/// bits.
const fn addressable(bits: u32) -> u64 {
    u64::MAX >> (u64::BITS + 1 - bits)
}

/// One amount of each [`Quantity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Amounts([u64; Quantity::ALL.len()]);

impl Amounts {
    /// Ceilings that bound nothing.
    pub const UNBOUNDED: Self = Self([u64::MAX; Quantity::ALL.len()]);

    /// The amount of a quantity.
    #[must_use]
    pub const fn of(&self, quantity: Quantity) -> u64 {
        self.0[quantity as usize]
    }

    /// The most that can be held of a quantity under these ceilings. Memory
    /// is bounded by [`ADDRESSABLE`] as well, so a size that this host cannot
    /// represent is refused before a list of it is made.
    #[must_use]
    pub const fn limit(&self, quantity: Quantity) -> u64 {
        let ceiling = self.of(quantity);
        if matches!(quantity, Quantity::Memory) && ceiling > ADDRESSABLE {
            ADDRESSABLE
        } else {
            ceiling
        }
    }

    /// These amounts with another one for a quantity.
    #[must_use]
    pub const fn with(mut self, quantity: Quantity, amount: u64) -> Self {
        self.0[quantity as usize] = amount;
        self
    }
}

/// What is held of each quantity under its ceiling, and the most that was
/// held at one time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Levels {
    ceilings: Amounts,
    held: Amounts,
    peak: Amounts,
}

impl Levels {
    /// Nothing held under these ceilings.
    #[must_use]
    pub fn new(ceilings: Amounts) -> Self {
        Self::holding(ceilings, Amounts::default())
    }

    /// Some amounts held under these ceilings. An amount above its ceiling
    /// refuses the next hold of its quantity, one of nothing included.
    #[must_use]
    pub const fn holding(ceilings: Amounts, held: Amounts) -> Self {
        Self {
            ceilings,
            held,
            peak: held,
        }
    }

    /// Holds an amount more. An amount that reaches the ceiling is held.
    ///
    /// # Errors
    ///
    /// Returns the ceiling with the level asked for when the level would pass
    /// it. The level then stays as it was.
    pub fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Bound> {
        let (limit, held) = (self.ceilings.limit(quantity), self.held.of(quantity));
        let sum = held.checked_add(amount).filter(|&sum| sum <= limit);
        let Some(level) = sum else {
            return Err(Bound {
                name: quantity.name(),
                limit,
                observed: held.saturating_add(amount),
            });
        };
        self.held = self.held.with(quantity, level);
        if level > self.peak.of(quantity) {
            self.peak = self.peak.with(quantity, level);
        }
        Ok(())
    }

    /// Gives back an amount that is held.
    pub fn release(&mut self, quantity: Quantity, amount: u64) {
        let held = self.held.of(quantity);
        debug_assert!(amount <= held, "{} is released twice", quantity.name());
        self.held = self.held.with(quantity, held.saturating_sub(amount));
    }

    /// What is held.
    #[must_use]
    pub const fn held(&self) -> Amounts {
        self.held
    }

    /// The most that was held of each quantity at one time.
    #[must_use]
    pub const fn peak(&self) -> Amounts {
        self.peak
    }
}

/// The account an operation reserves its work and its results from.
///
/// An operation reserves before it works and before it grows what it holds.
/// Every implementation answers for every quantity, so no operation runs
/// under an account that ignores one.
pub trait Account {
    /// Why the account refuses a reservation.
    type Stop;

    /// Reserves steps before they are taken.
    ///
    /// # Errors
    ///
    /// Returns the stop that ends the operation. A refused reservation
    /// consumes nothing.
    fn spend(&mut self, steps: u64) -> Result<(), Self::Stop>;

    /// Holds an amount of a quantity before the operation grows by it.
    ///
    /// # Errors
    ///
    /// Returns the stop that ends the operation. A refused amount is not
    /// held. An implementation refuses memory beyond [`ADDRESSABLE`], also
    /// without a ceiling, because an operation takes a size that was granted
    /// as one that a list can have.
    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Self::Stop>;

    /// Gives back an amount that is held.
    fn release(&mut self, quantity: Quantity, amount: u64);
}

#[cfg(test)]
mod tests {
    use super::{ADDRESSABLE, Amounts, Levels, Quantity, addressable};
    use crate::diagnostic::Bound;

    /// BOUNDARY: an amount that reaches the ceiling is held and one more is
    /// refused with the level it asked for, also where the sum passes the
    /// greatest number. A refusal and a release leave the peak as it was.
    #[test]
    fn a_level_reaches_its_ceiling_and_never_passes_it() {
        let ceilings = Amounts::default().with(Quantity::Facts, 5);
        let mut levels = Levels::new(ceilings);
        assert_eq!(levels.hold(Quantity::Facts, 5), Ok(()));
        let bound = |observed| Bound {
            name: "facts",
            limit: 5,
            observed,
        };
        assert_eq!(levels.hold(Quantity::Facts, 1), Err(bound(6)));
        let most = levels.hold(Quantity::Facts, u64::MAX);
        assert_eq!(most, Err(bound(u64::MAX)));
        assert!(levels.hold(Quantity::Joins, 1).is_err());
        levels.release(Quantity::Facts, 3);
        assert_eq!(levels.held().of(Quantity::Facts), 2);
        assert_eq!(levels.peak().of(Quantity::Facts), 5);
        assert_eq!(levels.peak().of(Quantity::Joins), 0);
    }

    /// BOUNDARY: without a ceiling the memory still ends at the address space,
    /// and other quantities do not. An address of 32 bits, as WebAssembly has
    /// it, ends at one byte below two gibibytes.
    #[test]
    fn memory_without_a_ceiling_ends_at_the_address_space() {
        assert_eq!(addressable(32), (1 << 31) - 1);
        assert_eq!(addressable(64), (1 << 63) - 1);
        let mut levels = Levels::new(Amounts::UNBOUNDED);
        assert_eq!(levels.hold(Quantity::Memory, ADDRESSABLE), Ok(()));
        let bound = levels.hold(Quantity::Memory, 1).unwrap_err();
        assert_eq!(
            (bound.limit, bound.observed),
            (ADDRESSABLE, ADDRESSABLE + 1)
        );
        assert_eq!(levels.hold(Quantity::Joins, u64::MAX), Ok(()));
    }
}
