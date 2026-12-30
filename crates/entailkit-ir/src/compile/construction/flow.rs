// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Which rules take values from a recursion that creates them without end.
//!
//! A place is a slot of a signed relation with the constants of the atom it
//! stands in. A value flows from each place at which a body holds a variable
//! to each place at which the head holds it, and from each place that a head
//! writes to each compatible place that a body reads. A witness and a triple
//! term are made from the values of every variable that the body shares with
//! the head, so those places flow to the place of each. These are the edges of
//! weak acyclicity, the one criterion that covers a construction.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{Account, bytes_of, lists_bytes, map_bytes};
use entailkit_terms::{SymbolId, Term, TermError, TermId, TermStore};

use super::super::{Compiler, Fault, Step};
use crate::draft::Sign;
use crate::theory::{Rule, SignedAtom, constructed};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    sign: Sign,
    relation: SymbolId,
    slot: usize,
    constants: Vec<Option<TermId>>,
}

/// The places that a place flows to, and how the rules use it.
#[derive(Default)]
struct Node {
    next: Vec<usize>,
    written: bool,
    read: bool,
}

/// The places of one rule.
struct Law {
    /// Where the body holds a variable of the head, the parts of its triple
    /// terms included.
    frontier: Vec<usize>,
    /// Where the head holds a witness or a triple term.
    created: Vec<usize>,
}

/// The places of the rules with the flow between them.
#[derive(Default)]
struct Flow {
    index: BTreeMap<Place, usize>,
    nodes: Vec<Node>,
    laws: Vec<Law>,
}

impl<A: Account + ?Sized> Compiler<'_, '_, A> {
    /// Whether each rule reads a value of its head from a place that some
    /// recursion fills with new witnesses without end.
    ///
    /// The search takes a step for each argument of the rules and each operand
    /// beside it, for two compared places one and one for each operand, for
    /// each flow, and for each place and each flow that the walk from an
    /// existential rule passes.
    pub(super) fn endless(&mut self, rules: &[Rule]) -> Result<Vec<bool>, Fault> {
        self.hold_places(rules)?;
        let mut flow = Flow::default();
        for rule in rules {
            self.add_rule(&mut flow, rule)?;
        }
        self.add_flows(&mut flow)?;
        let mut endless = alloc::vec![false; rules.len()];
        for (rule, law) in rules.iter().zip(&flow.laws) {
            if rule.existentials == 0 {
                continue;
            }
            let reached = self.reached(&flow, &law.created)?;
            let reads = |law: &Law| {
                let mut places = law.frontier.iter();
                places.any(|&place| reached.get(place) == Some(&true))
            };
            if reads(law) {
                for (found, law) in endless.iter_mut().zip(&flow.laws) {
                    *found |= reads(law);
                }
            }
        }
        Ok(endless)
    }

    /// Whether a value at one of some places flows to each place.
    fn reached(&mut self, flow: &Flow, from: &[usize]) -> Result<Vec<bool>, Fault> {
        let mut reached = alloc::vec![false; flow.nodes.len()];
        let mut open = Vec::new();
        let mut next = from;
        loop {
            self.reserve(1 + next.len() as u64)?;
            for &place in next {
                if let Some(seen) = reached.get_mut(place).filter(|seen| !**seen) {
                    *seen = true;
                    open.push(place);
                }
            }
            let Some(place) = open.pop() else {
                return Ok(reached);
            };
            next = flow.nodes.get(place).map_or(&[], |node| &node.next);
        }
    }

    /// Reserves the steps that read the places of the rules, and holds the
    /// memory of everything but the flows between them.
    fn hold_places(&mut self, rules: &[Rule]) -> Result<(), Fault> {
        let (mut places, mut operands, mut parts) = (0_usize, 0_usize, 0_usize);
        for rule in rules {
            for atom in rule.body.iter().chain(&rule.head) {
                let width = arguments(&self.store, atom).map_err(stored)?.len();
                places = places.saturating_add(width);
                operands = operands.saturating_add(width.saturating_mul(width));
            }
            let built = usize::try_from(self.constructions(rule)).unwrap_or(usize::MAX);
            parts = parts.saturating_add(built.saturating_mul(3));
        }
        self.reserve((places as u64).saturating_add(operands as u64))?;
        let lists = rules.len().saturating_mul(2);
        let held = [
            map_bytes::<(Place, usize)>(places),
            // The operands of an atom, and a copy for each of its places.
            bytes_of::<Option<TermId>>(operands.saturating_mul(2)),
            lists_bytes::<Node>(1, places),
            bytes_of::<Law>(rules.len()),
            // The places of a body and of a head, and those a rule keeps.
            lists_bytes::<(u32, usize)>(lists, places),
            lists_bytes::<usize>(lists, places),
            map_bytes::<u32>(places.saturating_add(parts)),
            lists_bytes::<(&Place, usize)>(1, places),
            // One walk at a time: the places it saw and those still open.
            bytes_of::<bool>(places.saturating_add(rules.len())),
            lists_bytes::<usize>(1, places),
        ];
        self.work(held.into_iter().fold(0, u64::saturating_add))
    }

    /// Adds the places of one rule and the flows from its body to its head.
    fn add_rule(&mut self, flow: &mut Flow, rule: &Rule) -> Result<(), Fault> {
        let mut used = BTreeSet::new();
        let head = self.places(flow, rule, &rule.head, &mut used);
        let head = head.map_err(stored)?;
        let body = self.places(flow, rule, &rule.body, &mut BTreeSet::new());
        let body = body.map_err(stored)?;
        let created = |variable: u32| variable >= rule.universals();
        let mut frontier = Vec::new();
        for &(variable, from) in body.iter().filter(|(held, _)| used.contains(held)) {
            frontier.push(from);
            for &(held, to) in &head {
                if held == variable || created(held) {
                    self.flow(flow.nodes.get_mut(from), to)?;
                }
            }
        }
        for &place in &frontier {
            if let Some(node) = flow.nodes.get_mut(place) {
                node.read = true;
            }
        }
        for &(_, place) in &head {
            if let Some(node) = flow.nodes.get_mut(place) {
                node.written = true;
            }
        }
        let made = head.iter().filter(|(held, _)| created(*held));
        let created = made.map(|&(_, place)| place).collect();
        flow.laws.push(Law { frontier, created });
        Ok(())
    }

    /// Adds a flow from each place written to each compatible place read.
    fn add_flows(&mut self, flow: &mut Flow) -> Result<(), Fault> {
        let mut places = Vec::new();
        places.extend(flow.index.iter().map(|(place, &node)| (place, node)));
        let slot = |place: &Place| (place.sign, place.relation, place.slot);
        // The index has the places of one slot one after another.
        for group in places.chunk_by(|(left, _), (right, _)| slot(left) == slot(right)) {
            for &(place, from) in group {
                if flow.nodes.get(from).is_none_or(|node| !node.written) {
                    continue;
                }
                for &(other, to) in group {
                    if flow.nodes.get(to).is_none_or(|node| !node.read) {
                        continue;
                    }
                    self.reserve(1 + place.constants.len() as u64)?;
                    let mut operands = place.constants.iter().zip(&other.constants);
                    if operands.all(|(left, right)| left == right || left.xor(*right).is_some()) {
                        self.flow(flow.nodes.get_mut(from), to)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn flow(&mut self, from: Option<&mut Node>, to: usize) -> Result<(), Fault> {
        self.reserve(1)?;
        if let Some(node) = from {
            let grown = self.memory.grow(&mut node.next, 1, &mut *self.account);
            self.asked(grown)?;
            node.next.push(to);
        }
        Ok(())
    }

    /// The place of each variable in some atoms of a rule, and the variables
    /// used, the parts of a triple term included. A triple term stands as the
    /// variable after those of the rule. An argument of any other form has no
    /// place, and no evaluator reads it.
    fn places(
        &self,
        flow: &mut Flow,
        rule: &Rule,
        atoms: &[SignedAtom],
        used: &mut BTreeSet<u32>,
    ) -> Result<Vec<(u32, usize)>, TermError> {
        let width = u32::try_from(rule.variables.len()).unwrap_or(u32::MAX);
        let variable = |term| -> Result<Option<u32>, TermError> {
            Ok(match self.store.term(term)? {
                Term::Bound { index, .. } if *index < width => Some(width - 1 - index),
                _ => None,
            })
        };
        let mut places = Vec::new();
        for atom in atoms {
            let arguments = arguments(&self.store, atom)?;
            let mut constants = Vec::with_capacity(arguments.len());
            for &argument in arguments {
                let constant = matches!(self.store.term(argument)?, Term::Const(_));
                constants.push(constant.then_some(argument));
            }
            for (slot, &argument) in arguments.iter().enumerate() {
                let held =
                    if let Some(parts) = constructed(&self.store, self.constructor, argument)? {
                        for part in parts {
                            used.extend(variable(part)?);
                        }
                        width
                    } else if let Some(variable) = variable(argument)? {
                        used.insert(variable);
                        variable
                    } else {
                        continue;
                    };
                let place = Place {
                    sign: atom.sign,
                    relation: atom.relation,
                    slot,
                    constants: constants.clone(),
                };
                let node = *flow.index.entry(place).or_insert(flow.nodes.len());
                if node == flow.nodes.len() {
                    flow.nodes.push(Node::default());
                }
                places.push((held, node));
            }
        }
        Ok(places)
    }
}

fn stored(error: TermError) -> Fault {
    Fault::Here(Step::Whole, error.into())
}

/// The arguments of an atom. An atom that is no application has none.
fn arguments<'a>(store: &'a TermStore, atom: &SignedAtom) -> Result<&'a [TermId], TermError> {
    Ok(match store.term(atom.term)? {
        Term::App { arguments, .. } => arguments,
        _ => &[],
    })
}
