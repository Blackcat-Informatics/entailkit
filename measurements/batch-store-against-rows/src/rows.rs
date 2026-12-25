// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The baseline arm: a row-at-a-time materializing join over runs that
//! store each row at full width.
//!
//! The join stands in for the join of the donor engine. It takes one
//! frame at a time, searches a run for that frame alone and clones the
//! frame for each row that survives. The commit is the one the candidate
//! uses, over this arm's own format.

use std::cmp::Ordering;
use std::mem;

use crate::input::Input;
use crate::ledger::{DERIVED, Entry, Origin, Outcome, STATED};
use crate::tally::{Reader, Tally, lines};

/// The bindings a frame holds in place.
const INLINE: usize = 8;
/// The bytes of a frame: its bindings, their count and the header of its
/// sources. The sources are one block on the heap.
const FRAME: u64 = 8 * INLINE as u64 + 8 + 24;
/// The largest input the sort hands to a comparison sort.
const TINY: usize = 32;

/// One way the first literals of a body hold.
#[derive(Clone)]
struct Frame {
    bindings: [u64; INLINE],
    bound: usize,
    sources: Vec<u64>,
}

impl Frame {
    /// The frame of one stored row: its columns and its fact.
    fn of(row: &[u64]) -> Self {
        let columns = row.len() - 1;
        let mut bindings = [0; INLINE];
        bindings[..columns].copy_from_slice(&row[..columns]);
        Self {
            bindings,
            bound: columns,
            sources: vec![row[columns]],
        }
    }
}

/// Sorted distinct rows, one after another: the columns of a row and then
/// its fact number, each in eight bytes.
struct Run {
    stride: usize,
    words: Vec<u64>,
}

impl Run {
    fn rows(&self) -> usize {
        self.words.len() / self.stride
    }

    fn bytes(&self) -> u64 {
        8 * self.words.len() as u64
    }

    fn row(&self, at: usize) -> &[u64] {
        &self.words[at * self.stride..(at + 1) * self.stride]
    }

    /// Compares the first columns of a row with a prefix and charges the
    /// words it reads.
    fn compare(&self, at: usize, prefix: &[u64], reader: &mut Reader, cost: &mut u64) -> Ordering {
        for (column, wanted) in prefix.iter().enumerate() {
            let word = at * self.stride + column;
            *cost += reader.probe(8 * word as u64);
            let order = self.words[word].cmp(wanted);
            if order != Ordering::Equal {
                return order;
            }
        }
        Ordering::Equal
    }

    /// The first row of a range that is not before a prefix, or the
    /// first that is after it.
    fn bound(
        &self,
        prefix: &[u64],
        mut low: usize,
        mut high: usize,
        after: bool,
        reader: &mut Reader,
        cost: &mut u64,
    ) -> usize {
        while low < high {
            let middle = low + (high - low) / 2;
            let order = self.compare(middle, prefix, reader, cost);
            if order == Ordering::Less || (after && order == Ordering::Equal) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    /// The rows that begin with a prefix, by a search of the whole run.
    fn range(&self, prefix: &[u64], reader: &mut Reader, cost: &mut u64) -> (usize, usize) {
        let low = self.bound(prefix, 0, self.rows(), false, reader, cost);
        (
            low,
            self.bound(prefix, low, self.rows(), true, reader, cost),
        )
    }

    /// Whether the run holds a row. Keys arrive ascending, so the search
    /// gallops from the place the last key was found.
    fn holds(&self, key: &[u64], hint: &mut usize, reader: &mut Reader, cost: &mut u64) -> bool {
        let rows = self.rows();
        let (mut low, mut high, mut step) = (*hint, *hint, 1);
        while high < rows && self.compare(high, key, reader, cost) == Ordering::Less {
            low = high + 1;
            high += step;
            step *= 2;
        }
        let at = self.bound(key, low, high.min(rows), false, reader, cost);
        *hint = at;
        at < rows && self.compare(at, key, reader, cost) == Ordering::Equal
    }
}

/// The runs of one relation. `newest` holds the rows of the last commit,
/// and every settled run has more than twice the rows of the next.
struct Table {
    stride: usize,
    settled: Vec<Run>,
    newest: Run,
}

impl Table {
    fn new(stride: usize) -> Self {
        let words = Vec::new();
        Self {
            stride,
            settled: Vec::new(),
            newest: Run { stride, words },
        }
    }

    fn runs(&self) -> impl Iterator<Item = &Run> {
        self.settled.iter().chain([&self.newest])
    }

    /// Makes a run the newest. The run it replaces settles, and the
    /// settled runs then merge from the smallest for as long as one has
    /// at most twice the rows of those merged after it, in one pass over
    /// all of them.
    fn push(&mut self, run: Run, cost: &mut u64) {
        let previous = mem::replace(&mut self.newest, run);
        if previous.rows() == 0 {
            return;
        }
        let mut rows = previous.rows();
        let mut keep = self.settled.len();
        while keep > 0 && self.settled[keep - 1].rows() <= 2 * rows {
            keep -= 1;
            rows += self.settled[keep].rows();
        }
        let mut tail = self.settled.split_off(keep);
        tail.push(previous);
        if tail.len() > 1 {
            tail = vec![merged(self.stride, &tail, cost)];
        }
        self.settled.append(&mut tail);
    }

    /// Makes the runs that have rows one run, the newest. One run is
    /// moved and several are merged.
    fn collapse(&mut self, cost: &mut u64) {
        let stride = self.stride;
        let words = Vec::new();
        let mut runs = mem::take(&mut self.settled);
        runs.push(mem::replace(&mut self.newest, Run { stride, words }));
        runs.retain(|run| run.rows() > 0);
        if runs.len() > 1 {
            runs = vec![merged(stride, &runs, cost)];
        }
        if let Some(run) = runs.pop() {
            self.newest = run;
        }
    }
}

/// The rows of several runs in order. It reads every run once and writes
/// the result once.
fn merged(stride: usize, runs: &[Run], cost: &mut u64) -> Run {
    let mut words = Vec::with_capacity(runs.iter().map(|run| run.words.len()).sum());
    let mut next = vec![0; runs.len()];
    loop {
        let mut least: Option<usize> = None;
        for (number, run) in runs.iter().enumerate() {
            let before = |other: usize| run.row(next[number]) < runs[other].row(next[other]);
            if next[number] < run.rows() && least.is_none_or(before) {
                least = Some(number);
            }
        }
        let Some(number) = least else { break };
        words.extend_from_slice(runs[number].row(next[number]));
        next[number] += 1;
    }
    *cost += runs.iter().map(|run| lines(run.bytes())).sum::<u64>();
    *cost += lines(8 * words.len() as u64);
    Run { stride, words }
}

/// Sorts records by their first `key` words and keeps the order of equal
/// keys. It leaves ascending records alone, hands a tiny input to a
/// comparison sort and otherwise runs one radix pass for each byte that
/// differs between keys.
fn sort(words: &mut Vec<u64>, stride: usize, key: usize, cost: &mut u64) {
    let count = words.len() / stride;
    let bytes = 8 * words.len() as u64;
    if count < 2 {
        return;
    }
    if count <= TINY {
        *cost += 2 * lines(bytes);
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&left, &right| {
            words[left * stride..][..key].cmp(&words[right * stride..][..key])
        });
        let sorted = order
            .iter()
            .flat_map(|&at| &words[at * stride..(at + 1) * stride]);
        *words = sorted.copied().collect();
        return;
    }
    *cost += lines(bytes);
    let (mut every, mut any, mut ascending) = (vec![u64::MAX; key], vec![0; key], true);
    for at in 0..count {
        let row = &words[at * stride..][..key];
        for column in 0..key {
            every[column] &= row[column];
            any[column] |= row[column];
        }
        ascending &= at == 0 || words[(at - 1) * stride..][..key] <= *row;
    }
    if ascending {
        return;
    }
    let mut places = Vec::new();
    for column in (0..key).rev() {
        let differs = every[column] ^ any[column];
        places.extend(
            (0..64)
                .step_by(8)
                .filter(|shift| (differs >> shift) & 0xff != 0)
                .map(|shift| (column, shift)),
        );
    }
    let digit = |words: &[u64], at: usize, (column, shift): (usize, u32)| {
        ((words[at * stride + column] >> shift) & 0xff) as usize
    };
    *cost += lines(bytes) + 32 * places.len() as u64;
    let mut counts = vec![[0_usize; 256]; places.len()];
    for at in 0..count {
        for (table, &place) in counts.iter_mut().zip(&places) {
            table[digit(&words[..], at, place)] += 1;
        }
    }
    let mut spare = vec![0; words.len()];
    for (table, &place) in counts.iter().zip(&places) {
        *cost += 2 * lines(bytes);
        let mut start = [0_usize; 256];
        let mut sum = 0;
        for (slot, held) in start.iter_mut().zip(table) {
            *slot = sum;
            sum += held;
        }
        for at in 0..count {
            let slot = &mut start[digit(&words[..], at, place)];
            spare[*slot * stride..][..stride].copy_from_slice(&words[at * stride..][..stride]);
            *slot += 1;
        }
        mem::swap(words, &mut spare);
    }
}

/// Evaluates the two rules on an input to their fixpoint.
pub fn evaluate(input: &Input, tally: &mut Tally) -> Outcome {
    let stride = input.arity + 1;
    let mut log = Vec::new();
    let mut words = Vec::with_capacity(input.rows.len() * stride);
    for (claim, row) in input.rows.iter().enumerate() {
        words.extend_from_slice(row);
        words.push(log.len() as u64);
        log.push(Entry {
            path: false,
            row: row.clone().into(),
            origin: Origin::Stated(claim as u64),
        });
    }
    tally.logging += STATED * log.len() as u64;
    tally.search += lines(8 * words.len() as u64);
    let mut edge = Table::new(stride);
    edge.push(Run { stride, words }, &mut tally.search);
    let mut path = Table::new(stride);
    let mut first = true;
    while commit(input, &edge, &mut path, &mut log, first, tally) > 0 {
        first = false;
    }
    path.collapse(&mut tally.search);
    let all = &path.newest;
    let facts = (0..all.rows()).map(|at| {
        (
            all.row(at)[..input.arity].to_vec(),
            all.row(at)[input.arity],
        )
    });
    let facts: Vec<(Vec<u64>, u64)> = facts.collect();
    let question = input.question();
    let (low, high) = all.range(&question, &mut Reader::new(), &mut tally.logging);
    Outcome {
        question: (low < high).then(|| all.row(low)[input.arity]),
        bytes: edge.newest.bytes() + all.bytes(),
        rows: (edge.newest.rows() + all.rows()) as u64,
        facts,
        log,
    }
}

/// One commit of the `path` relation: the join of each rule, the removal
/// of duplicate and held rows, the record of each new fact and the new
/// run. It returns the number of new facts.
fn commit(
    input: &Input,
    edge: &Table,
    path: &mut Table,
    log: &mut Vec<Entry>,
    first: bool,
    tally: &mut Tally,
) -> usize {
    let (arity, stride) = (input.arity, input.arity + 1);
    let mut cost = 0;
    let mut frames: Vec<Frame> = Vec::new();
    if first {
        // The rule that copies an edge reads every edge once.
        for run in edge.runs() {
            cost += lines(run.bytes());
            frames.extend((0..run.rows()).map(|at| Frame::of(run.row(at))));
        }
    }
    let copied = frames.len();
    // The rule that extends a path takes each newest path as a frame.
    let delta = &path.newest;
    cost += lines(delta.bytes());
    let partial: Vec<Frame> = (0..delta.rows())
        .map(|at| Frame::of(delta.row(at)))
        .collect();
    cost += 2 * lines(FRAME * partial.len() as u64) + partial.len() as u64;
    let mut readers: Vec<Reader> = edge.runs().map(|_| Reader::new()).collect();
    let mut prefix = vec![0; arity - 1];
    for frame in &partial {
        prefix[..arity - 2].copy_from_slice(&frame.bindings[..arity - 2]);
        prefix[arity - 2] = frame.bindings[arity - 1];
        for (run, reader) in edge.runs().zip(&mut readers) {
            let (low, high) = run.range(&prefix, reader, &mut cost);
            for at in low..high {
                let row = run.row(at);
                cost += reader.probe(8 * (at * stride + arity - 1) as u64);
                cost += reader.probe(8 * (at * stride + arity) as u64);
                let mut next = frame.clone();
                next.bindings[arity] = row[arity - 1];
                next.bound = arity + 1;
                next.sources.push(row[arity]);
                frames.push(next);
            }
        }
    }
    // Every frame is written once with its block of sources and read
    // once for its head row.
    cost += 2 * lines(FRAME * frames.len() as u64) + frames.len() as u64;
    let mut records = Vec::with_capacity(frames.len() * stride);
    for (number, frame) in frames.iter().enumerate() {
        records.extend_from_slice(&frame.bindings[..arity - 1]);
        records.push(frame.bindings[frame.bound - 1]);
        records.push(number as u64);
    }
    cost += lines(8 * records.len() as u64);
    sort(&mut records, stride, arity, &mut cost);
    cost += lines(8 * records.len() as u64);
    let mut probes: Vec<(usize, Reader)> = path.runs().map(|_| (0, Reader::new())).collect();
    let mut taken = Reader::new();
    let mut words = Vec::new();
    let count = records.len() / stride;
    let mut at = 0;
    while at < count {
        let head = &records[at * stride..][..arity];
        let mut end = at + 1;
        while end < count && records[end * stride..][..arity] == *head {
            end += 1;
        }
        let mut held = false;
        for (run, (hint, reader)) in path.runs().zip(&mut probes) {
            held = held || run.holds(head, hint, reader, &mut cost);
        }
        if !held {
            // The frames of a rule are in body order, and the sort keeps
            // that order, so the first record is the least derivation.
            let number = records[at * stride + arity] as usize;
            let frame = &frames[number];
            let place = FRAME * number as u64;
            tally.logging += taken.probe(place) + taken.probe(place + FRAME - 1) + 1 + DERIVED;
            words.extend_from_slice(head);
            words.push(log.len() as u64);
            log.push(Entry {
                path: true,
                row: head.into(),
                origin: Origin::Rule {
                    rule: u32::from(number >= copied),
                    bindings: frame.bindings[..frame.bound].into(),
                    premises: frame.sources.clone().into(),
                },
            });
        }
        at = end;
    }
    let added = words.len() / stride;
    if added > 0 {
        // The commit that adds nothing is the last: the caller then merges
        // the runs into one.
        cost += lines(8 * words.len() as u64);
        path.push(Run { stride, words }, &mut cost);
    }
    tally.search += cost;
    added
}
