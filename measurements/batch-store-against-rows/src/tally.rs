// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The unit of work: one line of memory brought in.

/// The bytes of one line.
pub const LINE: u64 = 64;

/// The steps of one evaluation, by what they pay for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// The join, the sort, the removal of duplicate and held rows, the
    /// building of runs and the merges.
    pub search: u64,
    /// Recording the origin of each new fact and extracting a derivation.
    pub logging: u64,
}

/// The lines an in-order pass over this many bytes covers.
pub const fn lines(bytes: u64) -> u64 {
    bytes.div_ceil(LINE)
}

/// One reader of one array. A probe costs one step, unless it falls on
/// the line this reader touched last.
#[derive(Debug, Clone, Copy)]
pub struct Reader {
    last: u64,
}

impl Reader {
    /// A reader that has touched nothing.
    pub const fn new() -> Self {
        Self { last: u64::MAX }
    }

    /// The steps of a probe at a byte offset of the array.
    pub fn probe(&mut self, byte: u64) -> u64 {
        let line = byte / LINE;
        if line == self.last {
            return 0;
        }
        self.last = line;
        1
    }
}
