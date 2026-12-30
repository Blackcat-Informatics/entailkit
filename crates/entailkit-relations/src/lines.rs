// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The unit of work: one line of memory brought in.

use entailkit_core::Account;

/// The bytes of one line of memory.
const LINE: u64 = 64;

/// The steps of an in-order pass over this many bytes of one array.
///
/// A step is one line of 64 bytes brought in. A pass in order over an
/// array takes the lines it covers, and a read at one place takes one
/// step, or none when the read before it of that array brought in the
/// same line. The count follows the stored sizes and not the machine, so
/// it is the same on every target.
#[must_use]
pub const fn lines(bytes: u64) -> u64 {
    bytes.div_ceil(LINE)
}

/// The line that holds an element of an array of elements of one width.
#[inline]
pub(crate) const fn line(at: u64, width: u64) -> u64 {
    at.saturating_mul(width) / LINE
}

/// One reader of one array, which remembers the line it touched last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reader {
    last: u64,
}

impl Reader {
    /// A reader that has touched nothing.
    pub(crate) const fn new() -> Self {
        Self { last: u64::MAX }
    }

    /// Probes one line. It spends one step unless the reader touched that
    /// line last. The reader moves only once the line is paid for, so a
    /// refused line is owed again.
    #[inline]
    pub(crate) fn touch<A: Account + ?Sized>(
        &mut self,
        line: u64,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        if self.last != line {
            account.spend(1)?;
            self.last = line;
        }
        Ok(())
    }

    /// The steps of a pass in order from one line through another.
    #[inline]
    pub(crate) fn pass(&mut self, first: u64, last: u64) -> u64 {
        let covered = last.saturating_sub(first).saturating_add(1);
        let held = u64::from(self.last == first);
        self.last = last;
        covered - held
    }
}
