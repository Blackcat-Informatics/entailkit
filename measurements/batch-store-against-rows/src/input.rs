// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The input family: one graph for each arity and shape.

use std::collections::{BTreeSet, VecDeque};

/// The seed of every generated input.
const SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// The shape of a graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A random directed graph in which every node has the same number
    /// of successors.
    Bulk,
    /// One chain through every node.
    Deep,
}

impl Shape {
    /// The name a report prints.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bulk => "bulk",
            Self::Deep => "deep",
        }
    }
}

/// A fixed generator of pseudo-random numbers.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number below a bound.
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

/// One input: a graph, the ids of its constants and the question.
#[derive(Debug, Clone)]
pub struct Input {
    /// The arity of `edge` and of `path`.
    pub arity: usize,
    /// The shape of the graph.
    pub shape: Shape,
    /// The number of nodes.
    pub nodes: usize,
    /// The id of each label constant, one for each leading column.
    pub labels: Vec<u64>,
    /// The id of each node.
    pub ids: Vec<u64>,
    /// The edges as pairs of nodes.
    pub edges: Vec<(usize, usize)>,
    /// The `edge` rows as ids, ascending. The position of a row is the
    /// number of its claim.
    pub rows: Vec<Vec<u64>>,
    /// The node farthest from the first node.
    pub far: usize,
}

impl Input {
    /// The input of an arity and a shape over this many nodes. A bulk
    /// graph gives every node `degree` distinct successors.
    pub fn new(arity: usize, shape: Shape, nodes: usize, degree: usize) -> Self {
        let mut random = Random(SEED ^ ((arity as u64) << 32) ^ nodes as u64);
        let constants = arity - 2 + nodes;
        let mut ranks: Vec<u64> = (0..constants as u64).collect();
        for at in (1..constants).rev() {
            ranks.swap(at, random.below(at + 1));
        }
        let labels = ranks[..arity - 2].to_vec();
        let ids = ranks[arity - 2..].to_vec();
        let mut edges = Vec::new();
        match shape {
            Shape::Deep => edges.extend((1..nodes).map(|node| (node - 1, node))),
            Shape::Bulk => {
                for node in 0..nodes {
                    let mut chosen = BTreeSet::new();
                    while chosen.len() < degree {
                        let other = random.below(nodes);
                        if other != node {
                            chosen.insert(other);
                        }
                    }
                    edges.extend(chosen.into_iter().map(|other| (node, other)));
                }
            }
        }
        let mut input = Self {
            arity,
            shape,
            nodes,
            labels,
            ids,
            edges,
            rows: Vec::new(),
            far: 0,
        };
        let mut rows: Vec<Vec<u64>> = input
            .edges
            .iter()
            .map(|&(from, to)| input.row(from, to))
            .collect();
        rows.sort();
        input.rows = rows;
        input.far = input.farthest();
        input
    }

    /// The row of a pair of nodes: the labels and then the two ids.
    pub fn row(&self, from: usize, to: usize) -> Vec<u64> {
        let mut row = self.labels.clone();
        row.extend([self.ids[from], self.ids[to]]);
        row
    }

    /// The `path` row the question asks for.
    pub fn question(&self) -> Vec<u64> {
        self.row(0, self.far)
    }

    /// The nodes each node reaches in one step.
    fn successors(&self) -> Vec<Vec<usize>> {
        let mut successors = vec![Vec::new(); self.nodes];
        for &(from, to) in &self.edges {
            successors[from].push(to);
        }
        successors
    }

    /// The node at the greatest distance from the first node, and the
    /// least such node when several are as far.
    fn farthest(&self) -> usize {
        let successors = self.successors();
        let mut distance = vec![usize::MAX; self.nodes];
        let mut queue = VecDeque::from([0]);
        distance[0] = 0;
        while let Some(node) = queue.pop_front() {
            for &next in &successors[node] {
                if distance[next] == usize::MAX {
                    distance[next] = distance[node] + 1;
                    queue.push_back(next);
                }
            }
        }
        let mut far = 0;
        for node in 0..self.nodes {
            if distance[node] != usize::MAX && distance[node] > distance[far] {
                far = node;
            }
        }
        far
    }

    /// Every `path` row, by a search from each node. This is the
    /// reference the arms are checked against on a tiny input.
    pub fn closure(&self) -> BTreeSet<Vec<u64>> {
        let successors = self.successors();
        let mut rows = BTreeSet::new();
        for start in 0..self.nodes {
            let mut seen = vec![false; self.nodes];
            let mut stack = successors[start].clone();
            while let Some(node) = stack.pop() {
                if !seen[node] {
                    seen[node] = true;
                    rows.insert(self.row(start, node));
                    stack.extend(&successors[node]);
                }
            }
        }
        rows
    }
}
