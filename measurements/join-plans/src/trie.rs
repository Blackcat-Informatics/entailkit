// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Generic join on binary edges. Each sorted slice is a two-level
//! trie. At a variable intersect every incident projection, seeking
//! past all copies of a value at once. Expand occurrences at the leaf.

use crate::join::{Frame, Index, Proof, Row, Stats, equal, expand};

#[derive(Clone, Copy)]
struct Cursor<'a> {
    rows: &'a [Row],
    level: usize,
}

impl Cursor<'_> {
    fn head(self) -> Option<u32> {
        Some(self.rows.first()?.pair[self.level])
    }

    fn seek(&mut self, value: u32) {
        let n = self
            .rows
            .partition_point(|row| row.pair[self.level] < value);
        self.rows = &self.rows[n..];
    }
}

struct Join<'a> {
    indexes: &'a [&'a Index],
    width: usize,
    reading: u8,
    stats: &'a mut Stats,
    out: &'a mut Vec<Proof>,
}

impl Join<'_> {
    fn descend(&mut self, var: usize, mut frame: Frame) {
        if var == self.width {
            let mut leaves: [&[Row]; 3] = [&[]; 3];
            for (slot, index) in self.indexes.iter().enumerate() {
                let pair = index.vars.map(|v| frame.values[v]);
                leaves[slot] = equal(&index.rows, |r| r.pair, pair);
            }
            expand(&leaves[..self.indexes.len()], frame, self.reading, self.out);
            return;
        }
        let mut cursors = [Cursor {
            rows: &[],
            level: 0,
        }; 3];
        let mut n = 0;
        for index in self.indexes {
            let [a, b] = index.vars;
            if a == var {
                cursors[n] = Cursor {
                    rows: &index.rows,
                    level: 0,
                };
            } else if b == var {
                let rows = equal(&index.rows, |r| r.pair[0], frame.values[a]);
                cursors[n] = Cursor { rows, level: 1 };
            } else {
                continue;
            }
            n += 1;
        }
        let mut target = 0;
        'intersection: loop {
            for cursor in &mut cursors[..n] {
                cursor.seek(target);
                let Some(value) = cursor.head() else {
                    return;
                };
                if value > target {
                    target = value;
                    continue 'intersection;
                }
            }
            frame.values[var] = target;
            if var + 1 < self.width {
                self.stats.peak(var + 1, (var + 1) * size_of::<Frame>());
            }
            self.descend(var + 1, frame);
            let Some(next) = target.checked_add(1) else {
                return;
            };
            target = next;
        }
    }
}

pub(crate) fn join(
    indexes: &[&Index],
    width: usize,
    reading: u8,
    stats: &mut Stats,
    out: &mut Vec<Proof>,
) {
    Join {
        indexes,
        width,
        reading,
        stats,
        out,
    }
    .descend(0, Frame::default());
}
