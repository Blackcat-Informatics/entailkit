// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Full dependency recording: every way a rule body holds.

use entailkit::ScopeId;
use entailkit_core::Account;
use entailkit_relations::{Solutions, lines};

use crate::evaluate::State;
use crate::program::{Plan, Program};
use crate::tally::{Spent, Tally, count, index, narrow};

/// The mark of a fact that no record supports.
const ABSENT: u32 = u32::MAX;

/// The records of one rule: the value of each variable and the number of
/// each premise, all of one length, and the number of each conclusion.
#[derive(Debug, Default)]
struct Log {
    words: Vec<u32>,
    conclusions: Vec<u32>,
}

/// A record as its rule and its place among those of the rule.
type Place = (u32, u32);

/// Lists of records, one for each fact.
#[derive(Debug, Default)]
struct Index {
    ends: Vec<usize>,
    places: Vec<Place>,
}

impl Index {
    /// Groups records by fact.
    fn new(facts: usize, listed: &[(usize, Place)]) -> Self {
        let mut ends = vec![0; facts + 1];
        for &(fact, _) in listed {
            ends[fact + 1] += 1;
        }
        for at in 1..ends.len() {
            ends[at] += ends[at - 1];
        }
        let mut next = ends.clone();
        let mut places = vec![(0, 0); listed.len()];
        for &(fact, place) in listed {
            places[next[fact]] = place;
            next[fact] += 1;
        }
        Self { ends, places }
    }

    fn of(&self, fact: usize) -> &[Place] {
        &self.places[self.ends[fact]..self.ends[fact + 1]]
    }
}

/// The records of an evaluation and the least heights they give.
#[derive(Debug)]
pub(crate) struct Ledger {
    /// The records by the position of their rule.
    logs: Vec<Log>,
    /// The sources of the body literals of each rule.
    sources: Vec<Vec<usize>>,
    /// The variables and the head of each rule.
    shapes: Vec<(usize, usize)>,
    /// The first fact of each relation, when facts are counted across
    /// relations.
    starts: Vec<usize>,
    /// The least height of each fact.
    heights: Vec<u32>,
    /// The records that conclude each fact.
    concluding: Index,
}

/// A record as its rule, its values and the numbers of its premises.
pub(crate) type Record<'a> = (u32, &'a [u32], &'a [u32]);

impl Ledger {
    /// No records of the rules of a program.
    pub(crate) fn new(program: &Program) -> Self {
        let rules = (0_u32..)
            .take(program.rules())
            .map(|rule| program.rule(rule));
        let rules: Vec<&Plan> = rules.collect();
        let sources = |plan: &&Plan| plan.body.iter().map(|subgoal| subgoal.source).collect();
        Self {
            logs: rules.iter().map(|_| Log::default()).collect(),
            sources: rules.iter().map(sources).collect(),
            shapes: rules.iter().map(|plan| (plan.width, plan.head)).collect(),
            starts: Vec::new(),
            heights: Vec::new(),
            concluding: Index::default(),
        }
    }

    /// The words of one record of a rule.
    fn stride(&self, rule: usize) -> usize {
        self.shapes[rule].0 + self.sources[rule].len()
    }

    /// Records each way a rule body holds.
    pub(crate) fn record(
        &mut self,
        plan: &Plan,
        solutions: &Solutions,
        tally: &mut Tally,
    ) -> Spent<()> {
        let mut spend = count(&mut tally.logging);
        let words = &mut self.logs[plan.rule as usize].words;
        let before = lines(4 * words.len() as u64);
        let mut probe = solutions.probe(&mut spend)?;
        for at in 0..solutions.len() as u64 {
            for variable in 0..narrow(plan.width)? {
                let value = probe.value(variable, at, &mut spend)?;
                words.push(value.ok_or("a variable without a value")?);
            }
            for literal in 0..plan.body.len() {
                let fact = probe.fact(literal, at, &mut spend)?;
                words.push(narrow(fact.ok_or("a premise without a number")?)?);
            }
        }
        spend.spend(lines(4 * words.len() as u64) - before)
    }

    /// Gives each fact its least height from the records and the claims of
    /// some scopes. A fact that no record supports has none.
    ///
    /// The facts of one height settle together. A record whose last premise
    /// settles concludes its fact one higher, unless the fact is settled.
    pub(crate) fn settle(
        &mut self,
        state: &State<'_>,
        scopes: &[ScopeId],
        tally: &mut Tally,
    ) -> Spent<()> {
        if self.starts.is_empty() {
            self.conclude(state, tally)?;
        }
        let steps = &mut tally.logging;
        let facts = self.heights.len();
        self.heights.fill(ABSENT);
        let mut listed = Vec::new();
        let mut open: Vec<Vec<usize>> = Vec::new();
        for (rule, log) in self.logs.iter().enumerate() {
            open.push(vec![self.sources[rule].len(); log.conclusions.len()]);
            let records = log.words.chunks_exact(self.stride(rule));
            for (at, record) in records.enumerate() {
                let premises = &record[self.shapes[rule].0..];
                for (&source, &number) in self.sources[rule].iter().zip(premises) {
                    let place = (narrow(rule)?, narrow(at)?);
                    listed.push((self.starts[source] + number as usize, place));
                }
            }
        }
        let reading = Index::new(facts, &listed);
        // One step for each premise listed and one for each read back.
        *steps += 2 * listed.len() as u64;
        let mut level = Vec::new();
        for (node, claims) in state.program.claims.iter().enumerate() {
            for claim in claims.iter().filter(|claim| scopes.contains(&claim.scope)) {
                let number = state.find(node, &claim.row, steps)?;
                let fact = self.starts[node] + index(number.ok_or("a claim without a row")?);
                if self.heights[fact] == ABSENT {
                    self.heights[fact] = 0;
                    level.push(fact);
                }
            }
        }
        let mut height = 0;
        while !level.is_empty() {
            height += 1;
            *steps += level.len() as u64;
            let mut above = Vec::new();
            for (rule, at) in level.iter().flat_map(|&fact| reading.of(fact)) {
                let (rule, at) = (*rule as usize, *at as usize);
                open[rule][at] -= 1;
                if open[rule][at] == 0 {
                    *steps += 1;
                    let head = self.starts[self.shapes[rule].1];
                    let fact = head + self.logs[rule].conclusions[at] as usize;
                    if self.heights[fact] == ABSENT {
                        self.heights[fact] = height;
                        above.push(fact);
                    }
                }
            }
            level = above;
        }
        Ok(())
    }

    /// Numbers the facts across the relations and finds the fact each
    /// record concludes.
    fn conclude(&mut self, state: &State<'_>, tally: &mut Tally) -> Spent<()> {
        let mut facts = 0;
        for extent in &state.extents {
            self.starts.push(facts);
            facts += index(extent.rows.rows());
        }
        self.heights = vec![ABSENT; facts];
        for rule in 0..self.logs.len() {
            let (width, head) = self.shapes[rule];
            let plan = state.program.rule(narrow(rule)?);
            let stride = self.stride(rule);
            let log = &mut self.logs[rule];
            let run = state.extents[head].rows.sole().ok_or("several runs")?;
            let mut seek = entailkit_relations::Seek::new(run);
            let mut spend = count(&mut tally.logging);
            for record in log.words.chunks_exact(stride) {
                let values = &record[..width];
                let row = plan.head_row(|at| Ok(values.get(at as usize).copied()))?;
                let (low, _) = seek.range(&row, &mut spend)?;
                let number = seek.note(low, &mut spend)?;
                let number = number.ok_or("a record without a conclusion")?;
                log.conclusions.push(narrow(number)?);
            }
            let read = lines(4 * log.words.len() as u64);
            spend.spend(read + lines(4 * log.conclusions.len() as u64))?;
        }
        self.list(tally)
    }

    /// Lists the records by the fact each concludes.
    fn list(&mut self, tally: &mut Tally) -> Spent<()> {
        let mut listed = Vec::new();
        for (rule, log) in self.logs.iter().enumerate() {
            let start = self.starts[self.shapes[rule].1];
            for (at, &number) in log.conclusions.iter().enumerate() {
                listed.push((start + number as usize, (narrow(rule)?, narrow(at)?)));
            }
        }
        tally.logging += listed.len() as u64;
        self.concluding = Index::new(self.heights.len(), &listed);
        Ok(())
    }

    /// Removes the records a premise of which has no height.
    pub(crate) fn prune(&mut self, tally: &mut Tally) -> Spent<()> {
        for rule in 0..self.logs.len() {
            let (width, stride) = (self.shapes[rule].0, self.stride(rule));
            let log = &self.logs[rule];
            let mut kept = Log::default();
            for (record, &number) in log.words.chunks_exact(stride).zip(&log.conclusions) {
                let mut premises = self.sources[rule].iter().zip(&record[width..]);
                if premises.all(|(&node, &at)| self.height(node, u64::from(at)).is_some()) {
                    kept.words.extend_from_slice(record);
                    kept.conclusions.push(number);
                }
            }
            tally.logging += lines(4 * log.words.len() as u64) + lines(4 * kept.words.len() as u64);
            self.logs[rule] = kept;
        }
        self.list(tally)
    }

    /// The least height of a fact, or `None` when none supports it.
    pub(crate) fn height(&self, node: usize, number: u64) -> Option<u32> {
        let fact = self.starts.get(node)? + index(number);
        self.heights
            .get(fact)
            .copied()
            .filter(|&height| height != ABSENT)
    }

    /// The records that conclude a fact.
    pub(crate) fn concluding(&self, node: usize, number: u64) -> impl Iterator<Item = Record<'_>> {
        let places = self.concluding.of(self.starts[node] + index(number)).iter();
        places.map(|&(rule, at)| {
            let place = rule as usize;
            let (stride, width) = (self.stride(place), self.shapes[place].0);
            let start = at as usize * stride;
            let record = &self.logs[place].words[start..start + stride];
            (rule, &record[..width], &record[width..])
        })
    }

    /// The bytes of the records, the heights and the lists of the records
    /// by conclusion.
    pub(crate) fn bytes(&self) -> u64 {
        let words = |log: &Log| log.words.len() + log.conclusions.len();
        let words: usize = self.logs.iter().map(words).sum();
        let listed = 2 * self.concluding.places.len() + self.concluding.ends.len();
        4 * (words + self.heights.len() + listed) as u64
    }
}
