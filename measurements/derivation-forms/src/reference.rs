// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The reference check: exact tiny instances, circular derivations and
//! corrupted certificates.

use std::collections::BTreeSet;

use entailkit::{Information, Mismatch, Step, TermId};

use crate::certificate::{Certificate, Form, Refusal};
use crate::engine::{Case, text};
use crate::forms::{Disorder, Tree, order, permute, premises, rebased, unfold};
use crate::input::{Family, Input};

/// The tiny instances: a family and its least and greatest size.
const TINY: [(Family, usize, usize); 3] = [
    (Family::Deep, 2, 6),
    (Family::Bulk, 4, 12),
    (Family::Doubling, 1, 5),
];

/// The way one step of a certificate is corrupted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    /// A variable has another constant.
    Binding,
    /// A premise names its own step.
    Itself,
    /// A premise names a later step, or the position after the last.
    Later,
}

/// The corrupted certificates of one form that were refused.
#[derive(Debug, Clone, Copy)]
struct Refused {
    form: Form,
    cut: u64,
    binding: u64,
    itself: u64,
    later: u64,
}

impl Refused {
    const fn none(form: Form) -> Self {
        Self {
            form,
            cut: 0,
            binding: 0,
            itself: 0,
            later: 0,
        }
    }
}

/// Runs the reference check and returns its report.
pub(crate) fn run() -> Result<String, String> {
    let mut instances = 0_u32;
    let mut totals = [Form::Ordered, Form::Tree, Form::Unordered].map(Refused::none);
    for (family, least, greatest) in TINY {
        for size in least..=greatest {
            instance(&Input::new(family, size), &mut totals)
                .map_err(|error| format!("{family:?} {size}: {error}"))?;
            instances += 1;
        }
    }
    // Each step of these derivations is a sound use of a rule. Only the
    // circle they stand on is wrong.
    circular(&[[1, 1]], &[(1, 1, 0)])?;
    circular(&[[1, 2], [2, 1]], &[(2, 1, 1), (1, 2, 0)])?;
    let mut lines = vec![
        format!("check passed: {instances} instances in 3 forms, 2 circular derivations refused"),
        "form cut binding itself later".to_string(),
    ];
    for refused in totals {
        let name = refused.form.name();
        lines.push(format!(
            "{name} {} {} {} {}",
            refused.cut, refused.binding, refused.itself, refused.later
        ));
    }
    Ok(lines.join("\n"))
}

/// Checks every form of one instance and every corruption of each.
fn instance(input: &Input, totals: &mut [Refused; 3]) -> Result<(), String> {
    let case = Case::new(input)?;
    let candidate = case.answer()?.candidate;
    let levels = input.levels;
    let stated = match input.family {
        Family::Deep | Family::Bulk => 2 * levels,
        Family::Doubling => 3 * levels + 1,
    };
    if candidate.len() != stated {
        return Err(format!("{} steps and not {stated}", candidate.len()));
    }
    let expected = input.tree_steps();
    let tree = match unfold(&candidate, expected).map_err(text)? {
        Tree::Built(tree) if tree.len() as u64 == expected => tree,
        other => return Err(format!("the tree is not of {expected} steps: {other:?}")),
    };
    let Ok(Tree::Stopped(_)) = unfold(&candidate, expected - 1) else {
        return Err("a tree above its ceiling was built".to_string());
    };
    let shuffled = permute(&candidate);
    let standing = case.refusal(&case.evidence(shuffled.clone()))?;
    if standing.is_none() != topological(&shuffled) {
        return Err(format!("the permuted steps stand as {standing:?}"));
    }
    let (restored, _) = order(&shuffled).map_err(text)?;
    for steps in [&candidate, &tree, &restored] {
        let counted = case.checking_steps(&case.evidence(steps.clone()))?;
        let account = kernel_account(&case, steps)?;
        if counted != account {
            return Err(format!(
                "the kernel takes {counted} steps and not {account}"
            ));
        }
    }
    let constants = case.constants()?;
    for refused in totals {
        // The unordered form is corrupted before it is permuted, so that a
        // later step is one that may rest on the corrupted step.
        let (whole, base) = match refused.form {
            Form::Ordered => (&candidate, &candidate),
            Form::Tree => (&tree, &tree),
            Form::Unordered => (&shuffled, &candidate),
        };
        corrupt(&case, whole, base, &constants, refused)?;
    }
    Ok(())
}

/// Requires that one form passes whole and that every corruption of it is
/// refused. `whole` holds the steps of the form, and `base` holds the
/// steps that a corruption replaces one of.
fn corrupt(
    case: &Case,
    whole: &[Step],
    base: &[Step],
    constants: &BTreeSet<TermId>,
    refused: &mut Refused,
) -> Result<(), String> {
    let form = refused.form;
    let name = form.name();
    if let Some(refusal) = Certificate::new(case, form, whole.to_vec()).check(case)? {
        return Err(format!("the {name} form is refused: {refusal:?}"));
    }
    for length in 0..whole.len() {
        let cut = Certificate::new(case, form, whole[..length].to_vec());
        if cut.check(case)?.is_none() {
            return Err(format!("{length} steps of the {name} form pass"));
        }
        refused.cut += 1;
    }
    for (fault, at, step) in faults(base, constants) {
        let mut steps = base.to_vec();
        steps[at] = step;
        if form == Form::Unordered {
            steps = permute(&steps);
        }
        let found = Certificate::new(case, form, steps).check(case)?;
        if !meets(form, fault, found) {
            return Err(format!("{name} step {at} with {fault:?} gives {found:?}"));
        }
        match fault {
            Fault::Binding => refused.binding += 1,
            Fault::Itself => refused.itself += 1,
            Fault::Later => refused.later += 1,
        }
    }
    Ok(())
}

/// Whether a corrupted certificate fails the obligation its fault breaks.
/// The ordering pass can put a later step before the corrupted one, and
/// the kernel then refuses what the step concludes.
fn meets(form: Form, fault: Fault, found: Option<Refusal>) -> bool {
    match (form, fault) {
        (_, Fault::Binding) => {
            matches!(found, Some(Refusal::Kernel(Mismatch::Premise { .. })))
        }
        (Form::Unordered, Fault::Itself) => found == Some(Refusal::Pass(Disorder::Cycle)),
        (Form::Unordered, Fault::Later) => found.is_some(),
        _ => matches!(found, Some(Refusal::Kernel(Mismatch::Order { .. }))),
    }
}

/// Every step of a derivation with one binding or one premise replaced.
fn faults(steps: &[Step], constants: &BTreeSet<TermId>) -> Vec<(Fault, usize, Step)> {
    let mut faults = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        let Step::Rule {
            rule,
            substitution,
            premises: ports,
        } = step
        else {
            continue;
        };
        for (variable, bound) in substitution.iter().enumerate() {
            for &other in constants.iter().filter(|&other| other != bound) {
                let mut substitution = substitution.clone();
                substitution[variable] = other;
                let wrong = Step::Rule {
                    rule: *rule,
                    substitution,
                    premises: ports.clone(),
                };
                faults.push((Fault::Binding, at, wrong));
            }
        }
        for port in 0..ports.len() {
            for named in at..=steps.len() {
                let mut ports = ports.to_vec();
                ports[port] = u32::try_from(named).unwrap_or(u32::MAX);
                let fault = if named == at {
                    Fault::Itself
                } else {
                    Fault::Later
                };
                faults.push((fault, at, rebased(step, ports)));
            }
        }
    }
    faults
}

/// Whether every premise names an earlier step.
fn topological(steps: &[Step]) -> bool {
    steps.iter().enumerate().all(|(at, step)| {
        let mut named = premises(step).iter();
        named.all(|&premise| (premise as usize) < at)
    })
}

/// The steps the kernel reserves by the account the README states: one for
/// each selected scope, each step, each value of a substitution, each port
/// and each argument of a literal it reconstructs, the question included.
fn kernel_account(case: &Case, steps: &[Step]) -> Result<u64, String> {
    let theory = &case.theory;
    let width = |atom| theory.arguments(atom).map(<[TermId]>::len).map_err(text);
    let mut total = 1 + width(case.goal()?)?;
    for step in steps {
        total += 1;
        match step {
            Step::Claim(claim) => total += width(theory.claims()[*claim as usize].content.term)?,
            Step::Rule {
                rule,
                substitution,
                premises,
            } => {
                let law = &theory.rules()[*rule as usize];
                total += substitution.len() + premises.len() + width(law.head.term)?;
                for literal in &law.body {
                    total += width(literal.term)?;
                }
            }
        }
    }
    Ok(total as u64)
}

/// Requires that every form refuses a derivation that rests on itself.
///
/// The derivation states each edge and then, for each `(from, to, port)`,
/// the path from the first node to `to` by the rule that extends a path to
/// `from`. That path is concluded by the step at `port` among these. The
/// question is the path to the end of the last one, and no edge leaves the
/// first node, so the question does not follow.
fn circular(edges: &[[usize; 2]], extensions: &[(usize, usize, usize)]) -> Result<(), String> {
    let target = extensions.last().map_or(0, |&(_, to, _)| to);
    let input = Input::closure(Family::Deep, 3, edges, target, 0);
    let case = Case::new(&input)?;
    let information = case.attempt().information;
    if information != Information::Neither {
        return Err(format!("the circular question is {information:?}"));
    }
    let first = argument(&case, case.goal()?, 0)?;
    let mut steps: Vec<Step> = (0_u32..)
        .zip(edges)
        .map(|(at, _)| Step::Claim(at))
        .collect();
    for &(from, to, port) in extensions {
        let edge = edges.iter().position(|each| *each == [from, to]);
        let edge = edge.ok_or("no such edge")?;
        let stated = case.theory.claims()[edge].content.term;
        let ends = [
            first,
            argument(&case, stated, 0)?,
            argument(&case, stated, 1)?,
        ];
        steps.push(Step::Rule {
            rule: 1,
            substitution: ends.into(),
            premises: [edges.len() + port, edge]
                .map(|at| u32::try_from(at).unwrap_or(u32::MAX))
                .into(),
        });
    }
    let Err(Disorder::Later) = unfold(&steps, u64::MAX) else {
        return Err("a circular derivation was unfolded".to_string());
    };
    for form in [Form::Ordered, Form::Tree, Form::Unordered] {
        let steps = match form {
            Form::Unordered => permute(&steps),
            Form::Ordered | Form::Tree => steps.clone(),
        };
        let found = Certificate::new(&case, form, steps).check(&case)?;
        if !meets(form, Fault::Itself, found) {
            return Err(format!("a circular {} form gives {found:?}", form.name()));
        }
    }
    Ok(())
}

/// One argument of an atom of the theory.
fn argument(case: &Case, atom: TermId, at: usize) -> Result<TermId, String> {
    let arguments = case.theory.arguments(atom).map_err(text)?;
    arguments
        .get(at)
        .copied()
        .ok_or_else(|| format!("no argument {at}"))
}
