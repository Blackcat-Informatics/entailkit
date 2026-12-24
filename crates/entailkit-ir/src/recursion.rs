// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Detection of recursive rule sets.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_terms::SymbolId;

use crate::draft::Sign;
use crate::theory::Rule;

/// A relation read with one sign. Support and opposition of one relation
/// are derived separately, so they are separate nodes.
type Node = (SymbolId, Sign);

/// Finds the rules that close a dependency cycle.
///
/// A signed relation depends on every signed relation in the body of a rule
/// that has it as head. For each cycle the search closes, the result names
/// the rule whose body literal closes it and the relation that literal
/// reads. A recursive rule set gives at least one entry, and a rule set
/// that is not recursive gives none.
pub(crate) fn recursive_rules(rules: &[Rule]) -> BTreeSet<(u32, SymbolId)> {
    let mut edges: BTreeMap<Node, Vec<(Node, u32)>> = BTreeMap::new();
    for (position, rule) in (0_u32..).zip(rules) {
        let head = (rule.head.relation, rule.head.sign);
        let targets = edges.entry(head).or_default();
        targets.extend(
            rule.body
                .iter()
                .map(|literal| ((literal.relation, literal.sign), position)),
        );
    }

    let mut found = BTreeSet::new();
    let mut finished: BTreeMap<Node, bool> = BTreeMap::new();
    for &start in edges.keys() {
        if finished.contains_key(&start) {
            continue;
        }
        finished.insert(start, false);
        let mut stack = alloc::vec![(start, 0_usize)];
        while let Some(&(node, next)) = stack.last() {
            let edge = edges
                .get(&node)
                .and_then(|targets| targets.get(next))
                .copied();
            let Some((target, rule)) = edge else {
                finished.insert(node, true);
                stack.pop();
                continue;
            };
            if let Some(frame) = stack.last_mut() {
                frame.1 = next + 1;
            }
            match finished.get(&target) {
                None => {
                    finished.insert(target, false);
                    stack.push((target, 0));
                }
                Some(false) => {
                    found.insert((rule, target.0));
                }
                Some(true) => {}
            }
        }
    }
    found
}
