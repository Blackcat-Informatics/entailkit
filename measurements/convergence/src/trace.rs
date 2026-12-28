// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Compare projected deltas and outstanding work on a finite graph.

use crate::Result;
use std::io::Write;

pub(crate) type Edge = (usize, usize);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Edit {
    pub name: &'static str,
    pub seed: bool,
    pub oppose: bool,
    pub block: bool,
}

pub(crate) const TRACE: [Edit; 7] = {
    let empty = Edit {
        name: "initial",
        seed: false,
        oppose: false,
        block: false,
    };
    let seed = Edit {
        name: "seed",
        seed: true,
        ..empty
    };
    let both = Edit {
        name: "oppose",
        oppose: true,
        ..seed
    };
    [
        empty,
        seed,
        both,
        Edit {
            name: "block",
            block: true,
            ..both
        },
        Edit {
            name: "unblock",
            ..both
        },
        Edit {
            name: "withdraw",
            seed: false,
            ..both
        },
        Edit {
            name: "retract",
            ..empty
        },
    ]
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Signs(pub bool, pub bool);

impl Signs {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self(false, false) => "neither",
            Self(true, false) => "supported",
            Self(false, true) => "opposed",
            Self(true, true) => "both",
        }
    }
}

// Admission is for the one experimental view only. A negative edge
// cannot stay within its own stratum or read an unfinished higher one.
#[derive(Debug)]
pub(crate) struct View(());

impl View {
    pub(crate) fn admit(block_level: usize, output_level: usize) -> Result<Self> {
        if block_level >= output_level {
            return Err("block dependency must be strictly lower".into());
        }
        Ok(Self(()))
    }

    #[expect(
        clippy::unused_self,
        reason = "only an admitted view can read a negative dependency"
    )]
    pub(crate) fn apply(&self, lower: Signs, block: bool) -> Signs {
        Signs(lower.0 && !block, lower.1)
    }
}

/// The oracle rebuilds adjacency and visits reachable vertices in depth
/// first order. Neither the diagnostic frontier nor native facts enter it.
pub(crate) fn rebuild(n: usize, edges: &[Edge], seed: bool) -> u64 {
    let mut links = vec![Vec::new(); n];
    for &(a, b) in edges {
        links[a].push(b);
    }
    let mut stack = Vec::new();
    if seed {
        stack.push(0);
    }
    let mut visited = vec![false; n];
    while let Some(x) = stack.pop() {
        if !visited[x] {
            visited[x] = true;
            stack.extend(&links[x]);
        }
    }
    let mut mask = 0;
    for (i, live) in visited.into_iter().enumerate() {
        if live {
            mask |= 1 << i;
        }
    }
    mask
}

#[derive(Debug, Default)]
pub(crate) struct State {
    reached: u64,
    pending: u64,
}

impl State {
    fn update(&mut self, seed: bool) {
        assert_eq!(self.pending, 0);
        if !seed {
            self.reached = 0;
        } else if self.reached == 0 {
            self.reached = 1;
            self.pending = 1;
        }
    }

    fn advance(&mut self, edges: &[Edge]) {
        let mut next = 0;
        for &(a, b) in edges {
            if self.pending & (1 << a) != 0 {
                next |= 1 << b;
            }
        }
        self.pending = next & !self.reached;
        self.reached |= self.pending;
    }

    pub(crate) fn compare(
        &mut self,
        out: &mut impl Write,
        edges: &[Edge],
        target: usize,
        edit: Edit,
        expected: u64,
        view: &View,
    ) -> Result<()> {
        self.update(edit.seed);
        let goal = 1 << target;
        let mut prior = Signs(self.reached & goal != 0, edit.oppose);
        let mut round = 0;
        let mut first = None;
        loop {
            round += 1;
            self.advance(edges);
            let now = Signs(self.reached & goal != 0, edit.oppose);
            if first.is_none() && prior == now {
                first = Some((round, now, self.pending));
            }
            writeln!(
                out,
                "round edit={} i={round} reached={:#x} pending={:#x} projected={}",
                edit.name,
                self.reached,
                self.pending,
                now.label()
            )?;
            if self.pending == 0 {
                break;
            }
            assert!(round <= target + 1);
            prior = now;
        }
        assert_eq!(self.reached, expected);
        let settled = Signs(self.reached & goal != 0, edit.oppose);
        let upper = view.apply(settled, edit.block);
        assert_eq!(
            upper,
            Signs(!edit.block && expected & goal != 0, edit.oppose)
        );
        let (at, early, pending) = first.ok_or("no unchanged observation by quiescence")?;
        let scans = round * edges.len();
        let repeats = scans - edges.len();
        let reject = early != settled || pending != 0;
        writeln!(
            out,
            "delta edit={} seed={} opposition={} block={} first={at} early={} pending={pending:#x} reject={reject} settled={} visible={} rounds={round} first_reads={} reads={scans} repeat_reads={repeats}",
            edit.name,
            edit.seed,
            edit.oppose,
            edit.block,
            early.label(),
            settled.label(),
            upper.label(),
            at * edges.len()
        )?;
        Ok(())
    }
}

// With a distinct target and no previous reach facts, the very first
// addition can miss a later conclusion. Minimize vertices then edges.
fn separates(n: usize, edges: &[Edge]) -> bool {
    let mut state = State::default();
    state.update(true);
    state.advance(edges);
    let target = 1 << (n - 1);
    state.reached & target == 0 && rebuild(n, edges, true) & target != 0
}

pub(crate) fn minimize(out: &mut impl Write) -> Result<()> {
    assert!(View::admit(1, 1).is_err());
    let mut tested = 0;
    let mut best = None;
    for n in 2..=3 {
        let pairs: Vec<Edge> = (0..n)
            .flat_map(|x| (0..n).filter(move |&y| x != y).map(move |y| (x, y)))
            .collect();
        for mask in 0..(1 << pairs.len()) {
            let edges: Vec<Edge> = pairs
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, pair)| *pair)
                .collect();
            tested += 1;
            if separates(n, &edges) {
                let key = (n, edges.len(), edges);
                if best.as_ref().is_none_or(|prev| &key < prev) {
                    best = Some(key);
                }
            }
        }
    }
    let (n, _, edges) = best.ok_or("no separating example")?;
    for i in 0..edges.len() {
        let mut fewer = edges.clone();
        fewer.remove(i);
        assert!(!separates(n, &fewer));
    }
    assert_eq!(rebuild(n, &edges, false), 0);
    writeln!(
        out,
        "minimum tested={tested} n={n} edges={edges:?} edit=seed target={} early=neither settled=supported",
        n - 1
    )?;
    Ok(())
}
