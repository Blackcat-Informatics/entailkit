// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A partition contains only admitted rows for one reading. A row id
//! names a source occurrence, including when another row has equal terms.

use crate::cases::{Atom, Case};
use crate::{Result, batch, trie};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Frame {
    pub values: [u32; 4],
    pub ids: [usize; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Proof {
    pub reading: u8,
    pub frame: Frame,
}

#[derive(Default, Debug)]
pub(crate) struct Stats {
    pub partial: usize,
    pub payload: usize,
    pub index: usize,
}

impl Stats {
    pub(crate) fn peak(&mut self, rows: usize, bytes: usize) {
        self.partial = self.partial.max(rows);
        self.payload = self.payload.max(bytes);
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum Plan {
    Batch,
    Forward,
    Reverse,
    Delayed,
    Trie,
    Selector,
}

impl Plan {
    pub(crate) const ALL: [Self; 6] = [
        Self::Batch,
        Self::Forward,
        Self::Reverse,
        Self::Delayed,
        Self::Trie,
        Self::Selector,
    ];

    pub(crate) fn choose(case: &Case) -> Self {
        if case.body.len() == 3 && case.width() == 3 {
            Self::Trie
        } else {
            Self::Forward
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Row {
    pub pair: [u32; 2],
    pub id: usize,
}

#[derive(Debug)]
pub(crate) struct Index {
    pub vars: [usize; 2],
    pub rows: Vec<Row>,
}

impl Index {
    fn build(case: &Case, atom: Atom, reading: u8, after: bool, flip: bool) -> Self {
        let mut vars = atom.vars;
        if flip {
            vars.reverse();
        }
        let mut rows = Vec::new();
        for (id, f) in case.input.iter().enumerate() {
            if f.pred == atom.pred
                && f.negative == atom.negative
                && f.readings & (1 << reading) != 0
                && !(after && f.withdrawn)
            {
                let mut pair = f.pair;
                if flip {
                    pair.reverse();
                }
                rows.push(Row { pair, id });
            }
        }
        rows.sort_unstable();
        Self { vars, rows }
    }

    fn matches(&self, frame: Frame, bound: u8) -> &[Row] {
        let [a, b] = self.vars;
        if bound & (1 << a) == 0 {
            return &self.rows;
        }
        let x = frame.values[a];
        let y = frame.values[b];
        if bound & (1 << b) == 0 {
            equal(&self.rows, |r| r.pair[0], x)
        } else {
            equal(&self.rows, |r| r.pair, [x, y])
        }
    }
}

pub(crate) fn equal<T: Ord + Copy>(rows: &[Row], key: impl Fn(&Row) -> T, value: T) -> &[Row] {
    let start = rows.partition_point(|r| key(r) < value);
    let tail = &rows[start..];
    &tail[..tail.partition_point(|r| key(r) == value)]
}

#[derive(Debug)]
struct Step {
    slot: usize,
    bound: u8,
    index: Index,
}

impl Step {
    fn bind(&self, mut frame: Frame, row: Row) -> Frame {
        let [a, b] = self.index.vars;
        frame.values[a] = row.pair[0];
        frame.values[b] = row.pair[1];
        frame.ids[self.slot] = row.id;
        frame
    }
}

fn binary(steps: &[Step], reading: u8, stats: &mut Stats, out: &mut Vec<Proof>) {
    let mut frames = vec![Frame::default()];
    for (depth, step) in steps.iter().enumerate() {
        let last = depth + 1 == steps.len();
        let mut next = Vec::new();
        for &frame in &frames {
            for &row in step.index.matches(frame, step.bound) {
                let child = step.bind(frame, row);
                if last {
                    out.push(Proof {
                        reading,
                        frame: child,
                    });
                } else {
                    next.push(child);
                }
            }
        }
        let live = if depth == 0 { 0 } else { frames.len() } + next.len();
        stats.peak(live, live * size_of::<Frame>());
        frames = next;
    }
}

// A path can postpone x as well as its proof. A triangle needs both
// endpoints but can still postpone the product of their occurrences.
fn delayed(steps: &[Step], path: bool, reading: u8, stats: &mut Stats, out: &mut Vec<Proof>) {
    let mut first = &steps[0].index.rows[..];
    while let Some(&root) = first.first() {
        let n = first
            .partition_point(|r| r.pair[0] == root.pair[0] && (path || r.pair[1] == root.pair[1]));
        let prefix = steps[0].bind(Frame::default(), root);
        stats.peak(1, size_of::<Frame>());
        let mut second = steps[1].index.matches(prefix, steps[1].bound);
        while let Some(&edge) = second.first() {
            let m = second.partition_point(|r| r.pair == edge.pair);
            let mut pair = steps[1].bind(prefix, edge);
            let mut emit = |frame: Frame| {
                for &row in &first[..n] {
                    let mut solution = steps[0].bind(frame, row);
                    for r in &second[..m] {
                        solution.ids[1] = r.id;
                        out.push(Proof {
                            reading,
                            frame: solution,
                        });
                    }
                }
            };
            if steps.len() == 2 {
                emit(pair);
            } else {
                stats.peak(2, 2 * size_of::<Frame>());
                for &row in steps[2].index.matches(pair, steps[2].bound) {
                    pair = steps[2].bind(pair, row);
                    emit(pair);
                }
            }
            second = &second[m..];
        }
        first = &first[n..];
    }
}

pub(crate) fn expand(leaves: &[&[Row]], frame: Frame, reading: u8, out: &mut Vec<Proof>) {
    fn product(
        leaves: &[&[Row]],
        slot: usize,
        mut frame: Frame,
        reading: u8,
        out: &mut Vec<Proof>,
    ) {
        if slot == leaves.len() {
            out.push(Proof { reading, frame });
            return;
        }
        for row in leaves[slot] {
            frame.ids[slot] = row.id;
            product(leaves, slot + 1, frame, reading, out);
        }
    }
    product(leaves, 0, frame, reading, out);
}

pub(crate) fn run(case: &Case, plan: Plan, after: bool, stats: &mut Stats) -> Result<Vec<Proof>> {
    let plan = if plan == Plan::Selector {
        Plan::choose(case)
    } else {
        plan
    };
    let mut out = Vec::new();
    let path = plan == Plan::Delayed && case.width() > case.body.len();
    for reading in 0..case.readings {
        let mut bound = 0_u8;
        let mut steps = Vec::new();
        let mut bytes = 0;
        for i in 0..case.body.len() {
            let slot = if plan == Plan::Reverse {
                case.body.len() - 1 - i
            } else {
                i
            };
            let atom = case.body[slot];
            let [a, b] = atom.vars;
            let flip = match plan {
                Plan::Trie => b < a,
                Plan::Batch => false,
                Plan::Delayed if path && i == 0 => true,
                _ => bound & (1 << a) == 0 && bound & (1 << b) != 0,
            };
            let index = Index::build(case, atom, reading, after, flip);
            bytes += index.rows.len() * size_of::<Row>();
            steps.push(Step { slot, bound, index });
            bound |= (1 << a) | (1 << b);
        }
        stats.index = stats.index.max(bytes);
        match plan {
            Plan::Batch => batch::extend(
                case,
                &steps.iter().map(|s| &s.index).collect::<Vec<_>>(),
                reading,
                bytes,
                stats,
                &mut out,
            )?,
            Plan::Forward | Plan::Reverse => binary(&steps, reading, stats, &mut out),
            Plan::Delayed => delayed(&steps, path, reading, stats, &mut out),
            Plan::Trie => trie::join(
                &steps.iter().map(|s| &s.index).collect::<Vec<_>>(),
                case.width(),
                reading,
                stats,
                &mut out,
            ),
            Plan::Selector => unreachable!(),
        }
    }
    out.sort_unstable();
    Ok(out)
}
