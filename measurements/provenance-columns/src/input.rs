// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The inputs: rules and claims over numbered constants.

use std::collections::BTreeSet;
use std::fmt;

use crate::tally::index;

/// The first state of the sequence that draws a graph, and its multiplier.
const SEED: u64 = 0x6a09_e667_f3bc_c908;
const MULTIPLIER: u64 = 0x5851_f42d_4c95_7f2d;
/// The successors of a node of a random graph.
const DEGREE: usize = 3;

/// A relation applied to arguments. An argument is a constant in a claim
/// or a question and a variable in a rule, each by its number.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Atom {
    pub(crate) relation: &'static str,
    pub(crate) arguments: Vec<usize>,
}

impl fmt::Display for Atom {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = self.arguments.iter().map(|at| format!("v{at}"));
        let names = names.collect::<Vec<_>>().join(",");
        write!(formatter, "{}({names})", self.relation)
    }
}

/// The atom of a relation over some numbers.
pub(crate) fn atom(relation: &'static str, arguments: impl Into<Vec<usize>>) -> Atom {
    let arguments = arguments.into();
    Atom {
        relation,
        arguments,
    }
}

/// A rule. Its variables are numbered from zero.
#[derive(Debug, Clone)]
pub(crate) struct Law {
    pub(crate) variables: usize,
    pub(crate) head: Atom,
    pub(crate) body: Vec<Atom>,
}

fn law(variables: usize, head: Atom, body: &[Atom]) -> Law {
    Law {
        variables,
        head,
        body: body.to_vec(),
    }
}

/// A claim: its content, and whether the withdrawal takes it.
#[derive(Debug, Clone)]
pub(crate) struct Stated {
    pub(crate) content: Atom,
    /// The claim is in the scope `audit`, and in `survey` otherwise.
    pub(crate) audit: bool,
}

pub(crate) fn stated(content: Atom, audit: bool) -> Stated {
    Stated { content, audit }
}

/// The rules and the claims of one theory.
#[derive(Debug, Clone)]
pub(crate) struct Input {
    pub(crate) constants: usize,
    pub(crate) laws: Vec<Law>,
    pub(crate) claims: Vec<Stated>,
}

/// The rules that make one relation the transitive closure of `edge`.
fn closing(relation: &'static str) -> [Law; 2] {
    let edge = |from, to| atom("edge", [from, to]);
    let first = law(2, atom(relation, [0, 1]), &[edge(0, 1)]);
    let next = law(
        3,
        atom(relation, [0, 2]),
        &[atom(relation, [0, 1]), edge(1, 2)],
    );
    [first, next]
}

/// The rules of the closure family.
pub(crate) fn closure_laws() -> Vec<Law> {
    closing("path").to_vec()
}

/// The rules of the layered family.
pub(crate) fn layered_laws() -> Vec<Law> {
    let mut laws = closing("t").to_vec();
    laws.push(law(2, atom("q", [0, 1]), &[atom("t", [0, 1])]));
    let body = [atom("q", [0, 1]), atom("s", [1, 2])];
    laws.push(law(3, atom("q", [0, 2]), &body));
    laws
}

/// The edges of the chain of a number of nodes.
fn chain(nodes: usize) -> impl Iterator<Item = Atom> {
    (1..nodes).map(|node| atom("edge", [node - 1, node]))
}

impl Input {
    /// The closure of one chain, whose first edge the withdrawal takes.
    pub(crate) fn deep(nodes: usize) -> Self {
        let edges = chain(nodes).enumerate();
        Self {
            constants: nodes,
            laws: closure_laws(),
            claims: edges.map(|(at, edge)| stated(edge, at == 0)).collect(),
        }
    }

    /// The closure of a random graph. The withdrawal takes the edges that
    /// leave the first node.
    pub(crate) fn bulk(nodes: usize) -> Self {
        let edges = random_edges(nodes).into_iter();
        let claim = |[from, to]: [usize; 2]| stated(atom("edge", [from, to]), from == 0);
        Self {
            constants: nodes,
            laws: closure_laws(),
            claims: edges.map(claim).collect(),
        }
    }

    /// The layered rules on one chain with shortcuts from its second node,
    /// which the withdrawal takes.
    pub(crate) fn layered(nodes: usize) -> Self {
        let shortcuts = (3..nodes).map(|node| stated(atom("s", [1, node]), true));
        Self {
            constants: nodes,
            laws: layered_laws(),
            claims: chain(nodes)
                .map(|edge| stated(edge, false))
                .chain(shortcuts)
                .collect(),
        }
    }

    /// The closure of a chain of four nodes with an edge from its first to
    /// its last node, which the withdrawal takes.
    pub(crate) fn shortcut() -> Self {
        let edges = chain(4).map(|edge| stated(edge, false));
        Self {
            constants: 4,
            laws: closure_laws(),
            claims: edges.chain([stated(atom("edge", [0, 3]), true)]).collect(),
        }
    }

    /// Two relations that follow from each other, each constant with one
    /// claim. The withdrawal takes the claim about the first.
    pub(crate) fn cycle() -> Self {
        let laws = [("r", "p"), ("p", "r")];
        Self {
            constants: 2,
            laws: laws
                .map(|(head, body)| law(1, atom(head, [0]), &[atom(body, [0])]))
                .to_vec(),
            claims: vec![stated(atom("p", [0]), true), stated(atom("p", [1]), false)],
        }
    }

    /// Every atom of every relation over the constants.
    pub(crate) fn atoms(&self) -> Vec<Atom> {
        let mut shapes: Vec<(&'static str, usize)> = Vec::new();
        for held in self
            .laws
            .iter()
            .flat_map(|law| law.body.iter().chain([&law.head]))
        {
            let shape = (held.relation, held.arguments.len());
            if !shapes.contains(&shape) {
                shapes.push(shape);
            }
        }
        let mut atoms = Vec::new();
        for (relation, arity) in shapes {
            let mut rows = vec![Vec::new()];
            for _ in 0..arity {
                let longer = |row: &Vec<usize>| {
                    let row = row.clone();
                    (0..self.constants).map(move |last| [row.as_slice(), &[last]].concat())
                };
                rows = rows.iter().flat_map(longer).collect();
            }
            atoms.extend(rows.into_iter().map(|row| atom(relation, row)));
        }
        atoms
    }
}

/// The edges of a graph in which every node has [`DEGREE`] successors other
/// than itself, or every other node when there are fewer. A linear
/// congruential sequence modulo `2^64` draws them by its high half, which
/// is equal on every target, and a repeated draw is dropped.
fn random_edges(nodes: usize) -> Vec<[usize; 2]> {
    let mut drawn = BTreeSet::new();
    let mut state = SEED;
    for from in 0..nodes {
        let wanted = drawn.len() + DEGREE.min(nodes - 1);
        while drawn.len() < wanted {
            state = state.wrapping_mul(MULTIPLIER).wrapping_add(1);
            let to = (state >> 32) % nodes as u64;
            if to != from as u64 {
                drawn.insert([from, index(to)]);
            }
        }
    }
    drawn.into_iter().collect()
}
