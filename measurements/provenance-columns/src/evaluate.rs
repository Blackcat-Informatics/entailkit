// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The one evaluator of the arms, over the operators of the engine.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use entailkit::{PreparedTheory, ScopeId};
use entailkit_core::Account;
use entailkit_relations::{Records, Run, Seek, Solutions, Tiers, lines, merged};

use crate::ledger::Ledger;
use crate::program::{Plan, Program, Stratum};
use crate::tally::{Spent, Tally, count, index, narrow};

/// What an evaluation keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arm {
    /// No provenance.
    None,
    /// Every way a rule body holds.
    Every,
    /// A rule and a least height for each fact, with a queue by height.
    Columns,
    /// The same two integers, from one stratum of every relation.
    Flat,
    /// A rule and a commit for each fact, in the shipped order.
    Round,
}

impl Arm {
    /// The arms a verdict reads.
    pub(crate) const MEASURED: [Self; 4] = [Self::None, Self::Every, Self::Columns, Self::Flat];

    /// The name a report prints.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Every => "every",
            Self::Columns => "columns",
            Self::Flat => "flat",
            Self::Round => "round",
        }
    }

    /// Whether each fact has two integers that hold its least height.
    pub(crate) const fn candidate(self) -> bool {
        matches!(self, Self::Columns | Self::Flat)
    }

    /// Reads a theory into the strata this arm evaluates.
    pub(crate) fn program(self, theory: &PreparedTheory) -> Spent<Program> {
        Program::read(theory, self == Self::Flat)
    }
}

/// The rows of one relation and the two integers of each.
#[derive(Debug, Default)]
pub(crate) struct Extent {
    /// The rows. The annotation of a row is its number in the relation.
    pub(crate) rows: Tiers,
    /// The rows numbered so far.
    next: u64,
    /// The packed pair of each numbered row, for an arm that keeps one.
    notes: Vec<u64>,
    /// The least and the greatest height of a row.
    span: Option<(u32, u32)>,
}

/// One application of a rule in a commit.
struct Part<'a> {
    plan: &'a Plan,
    /// The literal that reads the newest rows.
    delta: Option<usize>,
    solutions: Solutions,
}

/// Candidates of one relation, each with its height and its rule.
#[derive(Debug)]
struct Bucket {
    records: Records,
    marks: Vec<(u32, u32)>,
}

/// The candidates that wait, by height and then by relation.
type Queue = BTreeMap<u32, BTreeMap<usize, Bucket>>;

/// The rows a commit adds to a relation, with the pair of each.
type Added = (usize, Run, Vec<u64>);

/// A state of an evaluation.
#[derive(Debug)]
pub(crate) struct State<'p> {
    pub(crate) program: &'p Program,
    pub(crate) arm: Arm,
    pub(crate) extents: Vec<Extent>,
    /// What `every` keeps.
    pub(crate) ledger: Option<Ledger>,
    /// The commits of all strata after their seeds.
    pub(crate) commits: u64,
    /// The greatest bytes of the candidates that wait.
    pub(crate) waiting: u64,
}

impl<'p> State<'p> {
    /// Evaluates a program from the claims of some scopes.
    pub(crate) fn evaluate(
        program: &'p Program,
        arm: Arm,
        scopes: &[ScopeId],
        tally: &mut Tally,
    ) -> Spent<Self> {
        let mut state = Self {
            program,
            arm,
            extents: Vec::new(),
            ledger: (arm == Arm::Every).then(|| Ledger::new(program)),
            commits: 0,
            waiting: 0,
        };
        state
            .extents
            .resize_with(program.arities.len(), Extent::default);
        for stratum in &program.strata {
            state.stratum(stratum, scopes, tally)?;
        }
        if let Some(mut ledger) = state.ledger.take() {
            ledger.settle(&state, scopes, tally)?;
            state.ledger = Some(ledger);
        }
        Ok(state)
    }

    /// Moves the state to a selection that leaves some scopes out.
    ///
    /// `every` removes the facts its records no longer support. Any other
    /// arm evaluates again each stratum whose stated rows change and each
    /// stratum that reads one of those.
    pub(crate) fn withdraw(&mut self, scopes: &[ScopeId], tally: &mut Tally) -> Spent<()> {
        if let Some(mut ledger) = self.ledger.take() {
            ledger.settle(self, scopes, tally)?;
            for (node, extent) in self.extents.iter_mut().enumerate() {
                let runs: Vec<&Run> = extent.rows.runs().collect();
                let mut held = |number| ledger.height(node, number).is_some();
                let run = merged(&runs, &mut held, &mut count(&mut tally.search))?;
                extent.rows.replace(run, &mut count(&mut tally.search));
            }
            ledger.prune(tally)?;
            self.ledger = Some(ledger);
            return Ok(());
        }
        let program = self.program;
        let mut changed = vec![false; program.arities.len()];
        for (node, claims) in program.claims.iter().enumerate() {
            tally.search += claims.len() as u64;
            changed[node] = claims.iter().any(|claim| !scopes.contains(&claim.scope));
        }
        for stratum in &program.strata {
            let reads = stratum.plans.iter().flat_map(|plan| &plan.body);
            let mut sources = reads.map(|subgoal| subgoal.source);
            if stratum.nodes.iter().any(|&node| changed[node]) || sources.any(|at| changed[at]) {
                for &node in &stratum.nodes {
                    changed[node] = true;
                    self.extents[node] = Extent::default();
                }
                self.stratum(stratum, scopes, tally)?;
            }
        }
        Ok(())
    }

    /// Takes one stratum from its seed to its end.
    fn stratum(&mut self, stratum: &Stratum, scopes: &[ScopeId], tally: &mut Tally) -> Spent<()> {
        self.seed(stratum, scopes, tally)?;
        let mut queue = Queue::new();
        let (mut commit, mut newest) = (0, 0);
        loop {
            commit += 1;
            self.commits += 1;
            let parts = self.parts(stratum, commit == 1, tally)?;
            let added = if self.arm.candidate() {
                let (height, added) = self.lowest(stratum, &parts, newest, &mut queue, tally)?;
                newest = height;
                added
            } else {
                self.first(stratum, &parts, commit, tally)?
            };
            let fresh = added.iter().any(|(_, run, _)| !run.is_empty());
            let grows = stratum.recursive && (fresh || !queue.is_empty());
            self.install(added, grows, tally)?;
            if !grows {
                return Ok(());
            }
        }
    }

    /// Adds the rows the claims in force state, at height zero.
    fn seed(&mut self, stratum: &Stratum, scopes: &[ScopeId], tally: &mut Tally) -> Spent<()> {
        let mut added = Vec::new();
        for &node in &stratum.nodes {
            let mut spend = count(&mut tally.search);
            let mut records = Records::new(self.program.arities[node]);
            for claim in &self.program.claims[node] {
                spend.spend(1)?;
                if scopes.contains(&claim.scope) {
                    spend.spend(claim.row.len() as u64)?;
                    records.push(&claim.row, &mut spend)?;
                }
            }
            let sorted = records.sort(&mut spend)?;
            let mut pick = |group: &[u64], _: &mut _| Spent::Ok(group[0]);
            let (run, kept) = sorted.run(&[], 0, &mut pick, &mut spend)?;
            added.push((node, run, vec![0; kept.len()]));
        }
        self.install(added, true, tally)
    }

    /// Applies the rules of a stratum to the newest rows. An application
    /// whose newest rows are none is left out.
    fn parts<'a>(
        &self,
        stratum: &'a Stratum,
        first: bool,
        tally: &mut Tally,
    ) -> Spent<Vec<Part<'a>>> {
        let mut parts = Vec::new();
        for plan in &stratum.plans {
            tally.search += 1;
            let once = (plan.deltas.is_empty() && first).then_some(None);
            let news = plan.deltas.iter().copied().filter(|&delta| {
                let extent = &self.extents[plan.body[delta].source];
                !extent.rows.newest().is_empty()
            });
            for delta in once.into_iter().chain(news.map(Some)) {
                let solutions = self.derive(plan, delta, tally)?;
                if !solutions.is_empty() {
                    parts.push(Part {
                        plan,
                        delta,
                        solutions,
                    });
                }
            }
        }
        Ok(parts)
    }

    /// The ways the body of a rule holds. Before the literal that reads the
    /// newest rows a literal of the stratum reads every row, and after it
    /// the settled ones.
    fn derive(&self, plan: &Plan, delta: Option<usize>, tally: &mut Tally) -> Spent<Solutions> {
        let mut spend = count(&mut tally.search);
        spend.spend(plan.width as u64)?;
        let mut solutions = Solutions::start(plan.width, &mut spend)?;
        for (place, (subgoal, pattern)) in plan.body.iter().zip(&plan.patterns).enumerate() {
            if solutions.is_empty() {
                break;
            }
            spend.spend(1)?;
            let rows = &self.extents[subgoal.source].rows;
            let runs: Vec<&Run> = match delta.map(|delta| place.cmp(&delta)) {
                Some(Ordering::Equal) => vec![rows.newest()],
                Some(Ordering::Greater) if subgoal.inside => rows.settled().iter().collect(),
                _ => rows.runs().collect(),
            };
            solutions = solutions.extend(pattern, &runs, &mut spend)?;
        }
        Ok(solutions)
    }

    /// The rows a commit adds in the shipped order, which keeps the first
    /// candidate of each row.
    fn first(
        &mut self,
        stratum: &Stratum,
        parts: &[Part<'_>],
        commit: u32,
        tally: &mut Tally,
    ) -> Spent<Vec<Added>> {
        if let Some(ledger) = &mut self.ledger {
            for part in parts {
                ledger.record(part.plan, &part.solutions, tally)?;
            }
        }
        let mut added = Vec::new();
        for &node in &stratum.nodes {
            let mut spend = count(&mut tally.search);
            let mut records = Records::new(self.program.arities[node]);
            let mut ends = Vec::new();
            for part in parts.iter().filter(|part| part.plan.head == node) {
                records.extend(&part.solutions, &part.plan.pattern, &mut spend)?;
                ends.push((records.len(), part.plan.rule));
            }
            let extent = &self.extents[node];
            let held: Vec<&Run> = extent.rows.runs().collect();
            let sorted = records.sort(&mut spend)?;
            let mut pick = |group: &[u64], _: &mut _| Spent::Ok(group[0]);
            let (run, kept) = sorted.run(&held, extent.next, &mut pick, &mut spend)?;
            let mut notes = Vec::new();
            if self.arm == Arm::Round {
                for number in kept {
                    let part = ends.partition_point(|&(end, _)| end <= number);
                    notes.push(self.program.pack(commit, ends[part].1));
                }
            }
            added.push((node, run, notes));
        }
        Ok(added)
    }

    /// The rows of least height among the candidates of a commit and those
    /// that wait, with that height. A stratum that reads none of its own
    /// relations takes all its candidates at once.
    fn lowest(
        &mut self,
        stratum: &Stratum,
        parts: &[Part<'_>],
        newest: u32,
        queue: &mut Queue,
        tally: &mut Tally,
    ) -> Spent<(u32, Vec<Added>)> {
        for part in parts {
            self.sort_out(part, newest, stratum.recursive, queue, tally)?;
        }
        let (height, mut buckets) = queue.pop_first().unwrap_or_default();
        let held = queue.values().flat_map(BTreeMap::iter);
        let waiting = held.map(|(&node, bucket)| {
            let row = 4 * (self.program.arities[node] as u64 + 3);
            row * bucket.records.len()
        });
        self.waiting = self.waiting.max(waiting.sum());
        let mut added = Vec::new();
        for &node in &stratum.nodes {
            let Some(Bucket { records, marks }) = buckets.remove(&node) else {
                added.push((node, Run::default(), Vec::new()));
                continue;
            };
            let mut spend = count(&mut tally.search);
            let extent = &self.extents[node];
            let held: Vec<&Run> = extent.rows.runs().collect();
            let sorted = records.sort(&mut spend)?;
            let rank = |number: u64| {
                let (height, rule) = marks[index(number)];
                (height, self.program.order(rule), number)
            };
            let mut pick = |group: &[u64], _: &mut _| {
                let least = group.iter().copied().min_by_key(|&number| rank(number));
                least.ok_or_else(|| "a row without a candidate".to_string())
            };
            let (run, kept) = sorted.run(&held, extent.next, &mut pick, &mut spend)?;
            let pair = |number| {
                let (height, rule) = marks[index(number)];
                self.program.pack(height, rule)
            };
            added.push((node, run, kept.into_iter().map(pair).collect()));
        }
        Ok((height, added))
    }

    /// Puts the candidates of one application under their heights.
    ///
    /// The newest rows of a recursive stratum have one height, and no row
    /// of it has a greater one. A literal whose rows are all at one height
    /// needs no read, and neither does one whose rows are not above a
    /// height that is known. The heights of any other literal are read for
    /// each solution.
    fn sort_out(
        &self,
        part: &Part<'_>,
        newest: u32,
        recursive: bool,
        queue: &mut Queue,
        tally: &mut Tally,
    ) -> Spent<()> {
        let plan = part.plan;
        let arity = self.program.arities[plan.head];
        let mut base = if part.delta.is_some() { newest } else { 0 };
        let span = |place: usize| {
            self.extents[plan.body[place].source]
                .span
                .unwrap_or_default()
        };
        for place in 0..plan.body.len() {
            let (least, greatest) = span(place);
            if least == greatest {
                base = base.max(least);
            }
        }
        let read: Vec<usize> = (0..plan.body.len())
            .filter(|&place| Some(place) != part.delta && span(place).1 > base)
            .collect();
        let number = part.solutions.len();
        let mut heights = vec![base; number];
        let mut probe = part.solutions.probe();
        for place in read.iter().copied() {
            let mut last = u64::MAX;
            for (at, height) in (0_u64..).zip(&mut heights) {
                let fact = probe.fact(place, at, &mut count(&mut tally.logging))?;
                let fact = fact.ok_or("a premise without a number")?;
                tally.beside += u64::from(last != fact / 8);
                last = fact / 8;
                *height = (*height).max(self.noted(plan.body[place].source, fact)?);
            }
        }
        let empty = || Bucket {
            records: Records::new(arity),
            marks: Vec::new(),
        };
        if read.is_empty() || !recursive {
            let key = if recursive { base + 1 } else { 0 };
            let bucket = queue.entry(key).or_default();
            let bucket = bucket.entry(plan.head).or_insert_with(empty);
            let mut spend = count(&mut tally.search);
            bucket
                .records
                .extend(&part.solutions, &plan.pattern, &mut spend)?;
            let marks = heights.iter().map(|height| (height + 1, plan.rule));
            bucket.marks.extend(marks);
        } else {
            let columns = arity as u64;
            tally.search += columns * lines(4 * number as u64);
            let mut uncounted = 0;
            let mut free = count(&mut uncounted);
            for (at, height) in (0_u64..).zip(&heights) {
                let bucket = queue.entry(height + 1).or_default();
                let bucket = bucket.entry(plan.head).or_insert_with(empty);
                let row = plan.head_row(|variable| probe.value(variable, at, &mut free))?;
                bucket.records.push(&row, &mut count(&mut tally.search))?;
                bucket.marks.push((height + 1, plan.rule));
            }
        }
        if !read.is_empty() {
            // Four bytes for each candidate, written once and read once.
            tally.logging += 2 * lines(4 * number as u64);
        }
        Ok(())
    }

    /// Adds the rows of a commit. The runs of a relation become one run at
    /// the end of its stratum.
    fn install(&mut self, added: Vec<Added>, grows: bool, tally: &mut Tally) -> Spent<()> {
        for (node, run, notes) in added {
            let extent = &mut self.extents[node];
            extent.next += run.rows();
            if self.arm.candidate() || self.arm == Arm::Round {
                tally.beside += lines(8 * notes.len() as u64);
                for note in &notes {
                    let height = narrow(note >> self.program.bits)?;
                    let (least, greatest) = extent.span.unwrap_or((height, height));
                    extent.span = Some((least.min(height), greatest.max(height)));
                }
                extent.notes.extend(notes);
            }
            let mut spend = count(&mut tally.search);
            if grows {
                let push = extent.rows.push(run, &mut spend)?;
                extent.rows.install(push, &mut spend);
                continue;
            }
            let mut runs: Vec<&Run> = extent.rows.runs().collect();
            if run.is_empty() && runs.len() < 2 {
                continue;
            }
            let whole = if runs.is_empty() {
                run
            } else {
                runs.push(&run);
                merged(&runs, &mut |_| true, &mut spend)?
            };
            extent.rows.replace(whole, &mut spend);
        }
        Ok(())
    }

    /// The number of a row of a relation.
    pub(crate) fn find(&self, node: usize, row: &[u32], steps: &mut u64) -> Spent<Option<u64>> {
        let mut spend = count(steps);
        for run in self.extents[node].rows.runs() {
            let mut seek = Seek::new(run);
            let (low, high) = seek.range(row, &mut spend)?;
            if low < high {
                return seek.note(low, &mut spend);
            }
        }
        Ok(None)
    }

    /// The rule and the height the columns hold for a row.
    pub(crate) fn pair(&self, node: usize, number: u64) -> Spent<(u32, u32)> {
        let held = self.extents[node].notes.get(index(number)).copied();
        let held = held.ok_or("a row without a pair")?;
        let bits = self.program.bits;
        Ok((narrow(held & ((1 << bits) - 1))?, narrow(held >> bits)?))
    }

    /// The height the columns hold for a row.
    fn noted(&self, node: usize, number: u64) -> Spent<u32> {
        self.pair(node, number).map(|(_, height)| height)
    }

    /// The height this arm holds for a row.
    pub(crate) fn height(&self, node: usize, number: u64) -> Spent<u32> {
        match &self.ledger {
            Some(ledger) => {
                let height = ledger.height(node, number);
                height.ok_or_else(|| "a row without a height".to_string())
            }
            None => self.noted(node, number),
        }
    }

    /// The number of facts.
    pub(crate) fn facts(&self) -> u64 {
        self.extents.iter().map(|extent| extent.rows.rows()).sum()
    }

    /// The bytes of the runs, and the bytes kept for provenance outside
    /// the numbers of the rows.
    pub(crate) fn bytes(&self) -> (u64, u64) {
        let runs = self.extents.iter().map(|extent| extent.rows.bytes());
        let notes = self
            .extents
            .iter()
            .map(|extent| 8 * extent.notes.len() as u64);
        let kept = self.ledger.as_ref().map_or(0, Ledger::bytes);
        (runs.sum(), notes.sum::<u64>() + kept)
    }

    /// Every fact as the number of its relation and its row.
    pub(crate) fn rows(&self) -> Spent<Vec<(usize, Vec<u32>)>> {
        let mut all = Vec::new();
        for (node, extent) in self.extents.iter().enumerate() {
            for run in extent.rows.runs() {
                let mut visit = |row: &[u32], _: u64, _: &mut _| {
                    all.push((node, row.to_vec()));
                    Spent::Ok(())
                };
                run.each(&mut visit, &mut count(&mut 0))?;
            }
        }
        all.sort_unstable();
        Ok(all)
    }
}
