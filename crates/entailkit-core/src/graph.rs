// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The strongly connected parts of a directed graph, found without recursion.

use alloc::vec;
use alloc::vec::Vec;

use crate::memory::{bytes_of, lists_bytes};

/// The strongly connected parts of a graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Components {
    /// The part of each node.
    pub part: Vec<usize>,
    /// The nodes of each part. A part comes after every part it leads to.
    pub members: Vec<Vec<usize>>,
}

/// The bytes that [`components`] holds for a graph of `nodes` nodes, in the
/// four groups a caller reserves in order.
#[must_use]
pub fn components_bytes(nodes: usize) -> [u64; 4] {
    [
        bytes_of::<(usize, Option<(usize, usize)>)>(nodes),
        lists_bytes::<(usize, usize)>(1, nodes.saturating_add(1)),
        lists_bytes::<Vec<usize>>(1, nodes),
        // The groups and the stack hold each node once.
        lists_bytes::<usize>(nodes.saturating_add(1), nodes.saturating_mul(2)),
    ]
}

/// Finds the strongly connected parts of the graph whose nodes are numbered
/// from zero to `nodes`. `successor(node, place)` is the node that the edge
/// at `place` of `node` leads to, and `None` past the last edge. `step` is
/// called once for each node entered and once for each edge followed, and
/// once more for each node left.
///
/// # Errors
///
/// Returns the first error that `step` returns.
pub fn components<E>(
    nodes: usize,
    successor: impl Fn(usize, usize) -> Option<usize>,
    mut step: impl FnMut() -> Result<(), E>,
) -> Result<Components, E> {
    const OPEN: usize = usize::MAX;
    let mut part = vec![OPEN; nodes];
    let mut parts: Vec<Vec<usize>> = Vec::new();
    // The number of each node in the order the walk enters it, and the
    // least number it reaches among the nodes that have no part yet.
    let mut numbers: Vec<Option<(usize, usize)>> = vec![None; nodes];
    let mut entered = 0;
    let mut stack = Vec::new();
    for root in 0..nodes {
        if numbers.get(root) != Some(&None) {
            continue;
        }
        let mut frames = vec![(root, 0_usize)];
        while let Some((node, taken)) = frames.pop() {
            step()?;
            if taken == 0 {
                set(&mut numbers, node, Some((entered, entered)));
                entered += 1;
                stack.push(node);
            } else if let Some(child) = successor(node, taken - 1) {
                lower(&mut numbers, &part, node, child);
            }
            if let Some(child) = successor(node, taken) {
                frames.push((node, taken + 1));
                if numbers.get(child) == Some(&None) {
                    frames.push((child, 0));
                }
                continue;
            }
            let own = numbers.get(node).copied().flatten();
            if own.is_some_and(|(number, low)| number == low) {
                let mut members = Vec::new();
                while let Some(member) = stack.pop() {
                    set(&mut part, member, parts.len());
                    members.push(member);
                    if member == node {
                        break;
                    }
                }
                parts.push(members);
            }
        }
    }
    Ok(Components {
        part,
        members: parts,
    })
}

fn set<T>(entries: &mut [T], at: usize, value: T) {
    if let Some(slot) = entries.get_mut(at) {
        *slot = value;
    }
}

/// Lets a node reach what a child reaches, unless the child has a part.
fn lower(numbers: &mut [Option<(usize, usize)>], part: &[usize], node: usize, child: usize) {
    if part.get(child).is_some_and(|&part| part != usize::MAX) {
        return;
    }
    let reached = numbers.get(child).copied().flatten();
    if let Some((slot, (_, low))) = numbers.get_mut(node).and_then(Option::as_mut).zip(reached) {
        slot.1 = low.min(slot.1);
    }
}
