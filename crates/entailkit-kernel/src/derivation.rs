// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of a derivation.
//!
//! One pass over the steps reconstructs the conclusion of each from the
//! theory. A premise is an earlier step, read by its position, so the pass
//! searches for no premise and needs no cycle check.

use alloc::vec::Vec;

use entailkit_core::bytes_of;
use entailkit_evidence::{Derivation, Mismatch, Step};
use entailkit_ir::{Force, Query};
use entailkit_terms::{Term, TermId};

use crate::judgment::Finding;
use crate::{Ground, Reader, Refusal, count};

/// Checks that a derivation concludes the question, and returns the sign
/// it concludes it with.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    question: &Query,
    derivation: &Derivation,
) -> Result<Finding, Refusal> {
    let mark = reader.mark();
    let conclusions = replay(reader, derivation)?;
    let Some(last) = conclusions.last() else {
        return Err(Mismatch::Empty.into());
    };
    let goal = reader.goal(question)?;
    if last.relation != question.relation || last.arguments != goal {
        return Err(Mismatch::Conclusion.into());
    }
    let sign = last.sign;
    drop((goal, conclusions));
    reader.rewind(mark);
    Ok(Finding::Holds(sign))
}

/// Checks every step of a derivation and returns the conclusion of each.
pub(crate) fn replay(
    reader: &mut Reader<'_>,
    derivation: &Derivation,
) -> Result<Vec<Ground>, Refusal> {
    reader.hold(bytes_of::<Ground>(derivation.steps.len()))?;
    let mut conclusions: Vec<Ground> = Vec::with_capacity(derivation.steps.len());
    for (index, step) in derivation.steps.iter().enumerate() {
        reader.meter.reserve(1)?;
        let position = u32::try_from(index).map_err(|_overflow| Mismatch::Length)?;
        let conclusion = match step {
            Step::Claim(claim) => premise(reader, position, *claim)?,
            Step::Rule {
                rule,
                substitution,
                premises,
            } => infer(
                reader,
                position,
                *rule,
                substitution,
                premises,
                &conclusions,
            )?,
        };
        conclusions.push(conclusion);
    }
    Ok(conclusions)
}

/// The conclusion of a step that uses a claim: its content, when the claim
/// is asserted in a selected scope.
pub(crate) fn premise(reader: &mut Reader<'_>, step: u32, claim: u32) -> Result<Ground, Refusal> {
    let theory = reader.theory;
    let found = usize::try_from(claim)
        .ok()
        .and_then(|at| theory.claims().get(at));
    let Some(found) = found else {
        return Err(Mismatch::Claim { step }.into());
    };
    if found.force != Force::Asserted {
        return Err(Mismatch::Quoted { step }.into());
    }
    if !reader.scopes.contains(&found.scope) {
        return Err(Mismatch::Scope { step }.into());
    }
    reader.instance(&found.content, &[])
}

/// The conclusion of a step that applies a rule: its head under the
/// substitution, when every value fits its variable and every premise
/// concludes its body literal. `earlier` holds the conclusions of the
/// steps before this one and no other, so a premise is an earlier step
/// exactly when it has a conclusion there.
fn infer(
    reader: &mut Reader<'_>,
    step: u32,
    rule: u32,
    substitution: &[TermId],
    premises: &[u32],
    earlier: &[Ground],
) -> Result<Ground, Refusal> {
    let theory = reader.theory;
    let law = usize::try_from(rule)
        .ok()
        .and_then(|at| theory.rules().get(at));
    let Some(law) = law else {
        return Err(Mismatch::Rule { step }.into());
    };
    if substitution.len() != law.variables.len() {
        return Err(Mismatch::Substitution {
            step,
            expected: count(law.variables.len()),
            found: count(substitution.len()),
        }
        .into());
    }
    reader.meter.reserve(substitution.len() as u64)?;
    for ((variable, &value), &ty) in (0_u32..).zip(substitution).zip(&law.variables) {
        if theory.terms().type_of(value)? != ty {
            return Err(Mismatch::Sort { step, variable }.into());
        }
        match theory.terms().term(value)? {
            Term::Const(_) => {}
            Term::Free(_) | Term::Bound { .. } => {
                return Err(Mismatch::Open { step, variable }.into());
            }
            Term::App { .. } | Term::Lam { .. } => {
                return Err(Mismatch::Value { step, variable }.into());
            }
        }
    }
    if premises.len() != law.body.len() {
        return Err(Mismatch::Ports {
            step,
            expected: count(law.body.len()),
            found: count(premises.len()),
        }
        .into());
    }
    for ((port, &premise), literal) in (0_u32..).zip(premises).zip(&law.body) {
        reader.meter.reserve(1)?;
        let concluded = usize::try_from(premise).ok().and_then(|at| earlier.get(at));
        let Some(concluded) = concluded else {
            return Err(Mismatch::Order { step, port }.into());
        };
        let mark = reader.mark();
        if reader.instance(literal, substitution)? != *concluded {
            return Err(Mismatch::Premise { step, port }.into());
        }
        reader.rewind(mark);
    }
    reader.instance(crate::head(reader.theory, law, rule)?, substitution)
}
