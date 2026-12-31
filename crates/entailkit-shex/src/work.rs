// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The account of one operation, with the memory it gives back at its end.

use alloc::vec::Vec;

use entailkit_core::Scratch;
use entailkit_evidence::{Meter, Stop};

/// The steps and the memory of one operation. An operation that ends in any
/// other way than by [`end`](Self::end) gives back all that it holds.
pub(crate) struct Work<'m> {
    meter: &'m mut dyn Meter,
    scratch: Scratch,
    /// What a part of the operation holds beside values that outlive it.
    nested: Scratch,
}

impl<'m> Work<'m> {
    pub(crate) fn new(meter: &'m mut dyn Meter) -> Self {
        Self {
            meter,
            scratch: Scratch::default(),
            nested: Scratch::default(),
        }
    }

    /// Reserves one step.
    pub(crate) fn step(&mut self) -> Result<(), Stop> {
        self.meter.reserve(1)
    }

    /// Reserves some steps at once.
    pub(crate) fn steps(&mut self, steps: usize) -> Result<(), Stop> {
        self.meter.reserve(steps as u64)
    }

    /// Holds some bytes until the operation ends.
    pub(crate) fn hold(&mut self, bytes: u64) -> Result<(), Stop> {
        self.scratch.hold(bytes, self.meter)
    }

    /// Holds what a map or a set of some entries requests for one more.
    pub(crate) fn enter<T>(&mut self, entries: usize) -> Result<(), Stop> {
        self.scratch.enter::<T, _>(entries, self.meter)
    }

    /// Appends to a list, with its room held first.
    pub(crate) fn push<T>(&mut self, list: &mut Vec<T>, item: T) -> Result<(), Stop> {
        self.scratch.grow(list, 1, self.meter)?;
        list.push(item);
        Ok(())
    }

    /// The total held by the parts under way, to give back what a part holds.
    pub(crate) const fn nested(&self) -> u64 {
        self.nested.held()
    }

    /// Holds some bytes until the part under way ends.
    pub(crate) fn hold_nested(&mut self, bytes: u64) -> Result<(), Stop> {
        self.nested.hold(bytes, self.meter)
    }

    /// Appends to a list of the part under way, with its room held first.
    pub(crate) fn push_nested<T>(&mut self, list: &mut Vec<T>, item: T) -> Result<(), Stop> {
        self.nested.grow(list, 1, self.meter)?;
        list.push(item);
        Ok(())
    }

    /// Gives back what the part that began at a mark holds.
    pub(crate) fn rewind_nested(&mut self, mark: u64) {
        self.nested.rewind(mark, self.meter);
    }

    /// Ends the operation and returns the bytes that stay held in the account
    /// for what it returns, which are `bytes` or all that it held if that is
    /// less. The rest is given back.
    pub(crate) fn end(mut self, bytes: u64) -> u64 {
        let kept = bytes.min(self.scratch.held());
        self.nested.rewind(0, self.meter);
        self.scratch.keep(0, kept, self.meter);
        kept
    }
}

impl Drop for Work<'_> {
    fn drop(&mut self) {
        self.nested.rewind(0, self.meter);
        self.scratch.rewind(0, self.meter);
    }
}
