// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The input families: rules, claims and a question over numbered
//! constants.

use std::collections::BTreeSet;

use crate::random::Random;

/// The seed of every random graph.
const SEED: u64 = 0x6a09_e667_f3bc_c908;
/// The successors of a node of a random graph.
const DEGREE: usize = 3;

/// The family of an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    /// The transitive closure of one chain.
    Deep,
    /// The transitive closure of a random directed graph.
    Bulk,
    /// Two rules with one body along a chain.
    Doubling,
}

/// A relation applied to arguments. An argument is a constant in a claim
/// or a question and a variable in a rule, each by its number.
#[derive(Debug, Clone)]
pub(crate) struct Atom {
    pub(crate) relation: &'static str,
    pub(crate) arguments: Vec<usize>,
}

/// A rule. Its variables are numbered from zero.
#[derive(Debug, Clone)]
pub(crate) struct Law {
    pub(crate) variables: usize,
    pub(crate) head: Atom,
    pub(crate) body: Vec<Atom>,
}

/// One theory and its question.
#[derive(Debug, Clone)]
pub(crate) struct Input {
    pub(crate) family: Family,
    /// The nodes of a graph, or the levels of the doubling family.
    pub(crate) size: usize,
    pub(crate) constants: usize,
    pub(crate) laws: Vec<Law>,
    pub(crate) claims: Vec<Atom>,
    pub(crate) question: Atom,
    /// The rule applications on the longest path of a proof of the
    /// question.
    pub(crate) levels: usize,
}

fn atom(relation: &'static str, arguments: &[usize]) -> Atom {
    Atom {
        relation,
        arguments: arguments.to_vec(),
    }
}

impl Input {
    /// The input of a family and a size.
    pub(crate) fn new(family: Family, size: usize) -> Self {
        match family {
            Family::Deep => {
                let edges: Vec<[usize; 2]> = (1..size).map(|node| [node - 1, node]).collect();
                Self::farthest(family, size, &edges)
            }
            Family::Bulk => Self::farthest(family, size, &random_edges(size)),
            Family::Doubling => {
                let body = [atom("p", &[0]), atom("r", &[0]), atom("next", &[0, 1])];
                let laws = ["p", "r"].map(|relation| Law {
                    variables: 2,
                    head: atom(relation, &[1]),
                    body: body.to_vec(),
                });
                let mut claims = vec![atom("p", &[0]), atom("r", &[0])];
                claims.extend((0..size).map(|level| atom("next", &[level, level + 1])));
                Self {
                    family,
                    size,
                    constants: size + 1,
                    laws: laws.to_vec(),
                    claims,
                    question: atom("p", &[size]),
                    levels: size,
                }
            }
        }
    }

    /// The closure of a graph with the question whether a path leads from
    /// the first node to `target`.
    pub(crate) fn closure(
        family: Family,
        nodes: usize,
        edges: &[[usize; 2]],
        target: usize,
        levels: usize,
    ) -> Self {
        let laws = vec![
            Law {
                variables: 2,
                head: atom("path", &[0, 1]),
                body: vec![atom("edge", &[0, 1])],
            },
            Law {
                variables: 3,
                head: atom("path", &[0, 2]),
                body: vec![atom("path", &[0, 1]), atom("edge", &[1, 2])],
            },
        ];
        Self {
            family,
            size: nodes,
            constants: nodes,
            laws,
            claims: edges.iter().map(|ends| atom("edge", ends)).collect(),
            question: atom("path", &[0, target]),
            levels,
        }
    }

    /// The closure of a graph with the question about the node farthest
    /// from the first, and the first such node when several are as far.
    fn farthest(family: Family, nodes: usize, edges: &[[usize; 2]]) -> Self {
        let mut reached = BTreeSet::from([0]);
        let mut frontier = reached.clone();
        let mut levels = 0;
        loop {
            let next: BTreeSet<usize> = edges
                .iter()
                .filter(|[from, to]| frontier.contains(from) && !reached.contains(to))
                .map(|&[_, to]| to)
                .collect();
            if next.is_empty() {
                break;
            }
            reached.extend(&next);
            frontier = next;
            levels += 1;
        }
        let target = frontier.first().copied().unwrap_or(0);
        Self::closure(family, nodes, edges, target, levels)
    }

    /// The steps the recurrence of the family gives the proof tree. A
    /// closure level adds a rule step and a claim to the tree below it. A
    /// doubling level adds a rule step and a claim to two trees of the
    /// level below.
    pub(crate) fn tree_steps(&self) -> u64 {
        let (below, copies) = match self.family {
            Family::Deep | Family::Bulk => (0, 1),
            Family::Doubling => (1, 2),
        };
        (0..self.levels).fold(below, |steps: u64, _| {
            steps.saturating_mul(copies).saturating_add(2)
        })
    }
}

/// The edges of a graph in which every node has the same number of
/// distinct successors other than itself.
fn random_edges(nodes: usize) -> Vec<[usize; 2]> {
    let mut random = Random::new(SEED ^ nodes as u64);
    let mut edges = Vec::new();
    for from in 0..nodes {
        let mut others: Vec<usize> = (0..nodes).filter(|&node| node != from).collect();
        for _ in 0..DEGREE.min(others.len()) {
            let drawn = others.swap_remove(random.below(others.len()));
            edges.push([from, drawn]);
        }
    }
    edges
}
