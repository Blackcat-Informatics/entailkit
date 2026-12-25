// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The positions of a pattern.

/// One position of a pattern over values of one kind.
///
/// A pattern reads a row when each constant is the value the row holds at
/// its position and each variable has one value at every position it
/// stands at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot<V> {
    /// The row holds this value at the position.
    Constant(V),
    /// The row holds the value of this variable at the position.
    Variable(u32),
}
