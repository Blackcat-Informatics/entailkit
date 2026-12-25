// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The clauses of the rule for promotion, and the verdict they give.

use crate::certificate::Form;

/// Why the check of the ordered form breaks the clause against a search of
/// a structure that grows, on every input.
///
/// The source of the kernel gives this and no count does. For each claim
/// step that is in range and asserted, line 70 of
/// `crates/entailkit-kernel/src/derivation.rs` looks up the scope of the
/// claim in the ordered set of the scopes that the request selects. A
/// request can select every scope that a theory declares.
const GROWING_SEARCH: Option<&str> = Some(
    "each claim step searches the set of selected scopes, which can grow with \
     the scopes of the theory and holds 1 entry on every measured input",
);

/// Why the check of the ordered form breaks the clause against a cycle
/// check. It does not: line 129 of the same file reads each premise by
/// its position among the conclusions of the earlier steps, and the kernel
/// marks no step.
const CYCLE_CHECK: Option<&str> = None;

/// The two measures of a form that the baselines bound.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Weight {
    pub(crate) bytes: u64,
    pub(crate) checking: u64,
}

/// What the clauses read of one input.
#[derive(Debug)]
pub(crate) struct Costs {
    /// The family and the size.
    pub(crate) input: String,
    pub(crate) evaluation: u64,
    pub(crate) ordered: Weight,
    /// The baselines that were built.
    pub(crate) baselines: Vec<(Form, Weight)>,
}

impl Costs {
    /// The built baselines whose measure is below that of the ordered
    /// form, each with the input.
    fn lighter(&self, measure: fn(Weight) -> u64) -> impl Iterator<Item = String> {
        let bound = measure(self.ordered);
        self.baselines
            .iter()
            .filter(move |(_, weight)| measure(*weight) < bound)
            .map(|(form, _)| format!("{} against the {}", self.input, form.name()))
    }
}

/// One line for each clause, with the inputs on which it fails, and the
/// verdict. A reference check that fails and a count that differs between
/// targets are no clause here, because each gives the verdict to refuse.
pub(crate) fn judge(costs: &[Costs]) -> Vec<String> {
    let every = |reason: Option<&str>| -> Vec<String> {
        let broken = costs.iter().filter(|_| reason.is_some());
        broken.map(|each| each.input.clone()).collect()
    };
    let slow = costs
        .iter()
        .filter(|each| each.ordered.checking * 5 >= each.evaluation);
    let clauses = [
        (
            "no search of a growing structure",
            every(GROWING_SEARCH),
            GROWING_SEARCH,
        ),
        ("no cycle check", every(CYCLE_CHECK), CYCLE_CHECK),
        (
            "checking under 0.2 of evaluation",
            slow.map(|each| each.input.clone()).collect(),
            None,
        ),
        (
            "bytes not above a built baseline",
            costs
                .iter()
                .flat_map(|each| each.lighter(|weight| weight.bytes))
                .collect(),
            None,
        ),
        (
            "checking not above a built baseline",
            costs
                .iter()
                .flat_map(|each| each.lighter(|weight| weight.checking))
                .collect(),
            None,
        ),
    ];
    let verdict = if clauses.iter().all(|(_, failed, _)| failed.is_empty()) {
        "promote"
    } else {
        "keep the baseline"
    };
    let mut lines: Vec<String> = clauses
        .into_iter()
        .map(|(clause, failed, reason)| {
            if failed.is_empty() {
                return format!("clause: {clause}: holds on every input");
            }
            let reason = reason.map(|reason| format!(": {reason}"));
            let inputs = failed.join(", ");
            format!(
                "clause: {clause}: fails on {inputs}{}",
                reason.unwrap_or_default()
            )
        })
        .collect();
    lines.push(format!(
        "verdict: {verdict}, or refuse when a count differs between targets"
    ));
    lines
}
