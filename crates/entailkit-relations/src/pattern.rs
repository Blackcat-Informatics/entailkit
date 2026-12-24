// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Reading a row through a pattern.

use entailkit_terms::TermId;

/// One position of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The row holds this term at the position.
    Constant(TermId),
    /// The row holds the value of this variable at the position.
    Variable(u32),
}

/// Extends a binding so that a pattern reads as a row, and returns whether
/// it can.
///
/// A variable that has a value reads only that value, and a variable
/// without one takes the term at its position. A pattern does not read a
/// row of another length, and a variable beyond the binding reads nothing.
/// When the result is `false` the binding can hold values the positions
/// before the failing one gave it, so a caller that tries several rows
/// starts each from its own copy.
pub fn bind(pattern: &[Slot], row: &[TermId], binding: &mut [Option<TermId>]) -> bool {
    let agrees = |(slot, &value): (&Slot, &TermId)| match *slot {
        Slot::Constant(term) => term == value,
        Slot::Variable(variable) => usize::try_from(variable)
            .ok()
            .and_then(|at| binding.get_mut(at))
            .is_some_and(|held| *held.get_or_insert(value) == value),
    };
    pattern.len() == row.len() && pattern.iter().zip(row).all(agrees)
}
