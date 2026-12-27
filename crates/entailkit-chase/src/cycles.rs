// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The search for a cycle through the creation of a witness.
//!
//! Some edges of a graph are creating edges. The analysis of each criterion
//! draws its own graph and accepts when no cycle has a creating edge.

use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{bytes_of, lists_bytes};
use entailkit_datalog::Halt;
use entailkit_evidence::Mismatch;

use crate::acyclicity::Desk;

/// A step from one node to another: the node it leads to and, for a
/// creating edge, the rule that creates the witness.
type Edge = (usize, Option<u32>);

/// The nodes, numbered from zero, with the edges that leave each.
#[derive(Default)]
pub(crate) struct Steps {
    edges: Vec<Vec<Edge>>,
}

impl Steps {
    /// Adds a node and returns its number.
    pub(crate) fn node(&mut self, desk: &mut Desk<'_>) -> Result<usize, Halt> {
        desk.memory.grow(&mut self.edges, 1, desk.meter)?;
        self.edges.push(Vec::new());
        Ok(self.edges.len() - 1)
    }

    pub(crate) fn link(
        &mut self,
        from: usize,
        edge: Edge,
        desk: &mut Desk<'_>,
    ) -> Result<(), Halt> {
        desk.meter.reserve(1)?;
        if let Some(edges) = self.edges.get_mut(from) {
            desk.memory.grow(edges, 1, desk.meter)?;
            edges.push(edge);
        }
        Ok(())
    }

    /// The greatest number of creating edges on a path to each node. For a
    /// graph with a cycle through a creating edge, the first rule whose
    /// witness such a cycle creates.
    pub(crate) fn ranks(&self, desk: &mut Desk<'_>) -> Result<Result<Vec<u32>, u32>, Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        let mark = desk.memory.held();
        let number = self.edges.len();
        let listed = bytes_of::<u32>(number).saturating_mul(2);
        desk.memory.hold(listed, desk.meter)?;
        let (part, parts) = self.parts(desk)?;
        let home = |node: usize| part.get(node).copied().ok_or(fault);
        let mut refused: Option<u32> = None;
        let mut ranks = vec![0_u32; parts.len()];
        // A part comes after every part it leads to, so the reverse order
        // reads a part after every part that leads to it.
        for (from, members) in parts.iter().enumerate().rev() {
            let rank = ranks.get(from).copied().ok_or(fault)?;
            for &(target, creates) in members
                .iter()
                .filter_map(|&node| self.edges.get(node))
                .flatten()
            {
                desk.meter.reserve(1)?;
                let to = home(target)?;
                if to == from {
                    let least = creates.into_iter().chain(refused).min();
                    refused = least;
                    continue;
                }
                let reached = rank.saturating_add(u32::from(creates.is_some()));
                let slot = ranks.get_mut(to).ok_or(fault)?;
                *slot = reached.max(*slot);
            }
        }
        if let Some(rule) = refused {
            drop((part, parts, ranks));
            desk.memory.rewind(mark, desk.meter);
            return Ok(Err(rule));
        }
        let mut ranked = Vec::with_capacity(number);
        for node in 0..number {
            ranked.push(ranks.get(home(node)?).copied().ok_or(fault)?);
        }
        drop((part, parts, ranks));
        let kept = mark.saturating_add(bytes_of::<u32>(number));
        desk.memory.rewind(kept, desk.meter);
        Ok(Ok(ranked))
    }

    /// The strongly connected parts of the graph, each after every part it
    /// leads to, and the part of each node.
    fn parts(&self, desk: &mut Desk<'_>) -> Result<(Vec<usize>, Vec<Vec<usize>>), Halt> {
        const OPEN: usize = usize::MAX;
        let number = self.edges.len();
        let flat = bytes_of::<(usize, Option<(usize, usize)>)>(number);
        let walked = lists_bytes::<(usize, usize)>(1, number.saturating_add(1));
        let grouped = lists_bytes::<Vec<usize>>(1, number);
        // The groups and the stack hold each node once.
        let members = lists_bytes::<usize>(number.saturating_add(1), number.saturating_mul(2));
        for listed in [flat, walked, grouped, members] {
            desk.memory.hold(listed, desk.meter)?;
        }
        let mut part = vec![OPEN; self.edges.len()];
        let mut parts: Vec<Vec<usize>> = Vec::new();
        // The number of each node in the order the walk enters it, and the
        // least number it reaches among the nodes that have no part yet.
        let mut numbers: Vec<Option<(usize, usize)>> = vec![None; self.edges.len()];
        let mut entered = 0;
        let mut stack = Vec::new();
        for root in 0..self.edges.len() {
            if numbers.get(root) != Some(&None) {
                continue;
            }
            let mut frames = vec![(root, 0_usize)];
            while let Some((node, taken)) = frames.pop() {
                desk.meter.reserve(1)?;
                if taken == 0 {
                    set(&mut numbers, node, Some((entered, entered)));
                    entered += 1;
                    stack.push(node);
                } else if let Some(&(child, _)) = self.edge(node, taken - 1) {
                    lower(&mut numbers, &part, node, child);
                }
                if let Some(&(child, _)) = self.edge(node, taken) {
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
        Ok((part, parts))
    }

    fn edge(&self, node: usize, place: usize) -> Option<&Edge> {
        self.edges.get(node)?.get(place)
    }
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
