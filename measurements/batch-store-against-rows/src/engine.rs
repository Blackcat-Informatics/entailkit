// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The evaluator the checkout ships, through the facade, on the theory of
//! one input.

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::time::Instant;

use entailkit::{
    Body, Cancellation, Engine, Envelopes, EpistemicEnvelope, Evidence, Force, HostGrant,
    Information, Literal, Request, ResourceEnvelope, ScopeGrant, Selection, SourceRef, Step,
    TermRef, TheoryDraft, ValueEnvelope, VariableRef,
};

use crate::input::Input;

/// Ceilings no input of the family reaches.
const WIDE: ResourceEnvelope = ResourceEnvelope {
    source_units: 1 << 40,
    expanded_occurrences: 1 << 40,
    steps: 1 << 60,
    ..ResourceEnvelope::UNBOUNDED
};

/// What one attempt cost.
#[derive(Debug, Clone, Copy)]
pub struct Cost {
    /// The steps of the attempt, in evaluation and in checking.
    pub steps: u64,
    /// The steps of checking the proof again.
    pub checking: u64,
    /// The steps of the proof.
    pub proof: u64,
    /// The bytes of the proof: one for the kind of each step and four for
    /// each number.
    pub bytes: u64,
    /// The elapsed time of the attempt in microseconds.
    pub micros: u128,
}

fn text(error: impl Debug) -> String {
    format!("{error:?}")
}

/// A request for a question under a step ceiling.
fn request(question: entailkit::QueryRef, steps: u64) -> Request {
    Request {
        question,
        scope: "survey".into(),
        contract: Selection::signed_rules(),
        envelopes: Envelopes {
            resource: ResourceEnvelope { steps, ..WIDE },
            epistemic: EpistemicEnvelope {
                scopes: BTreeSet::from(["survey".into()]),
            },
            value: ValueEnvelope::default(),
        },
    }
}

/// Runs one attempt on the theory of an input.
///
/// # Errors
///
/// Returns what refused the theory or the request, and reports an attempt
/// that does not support the question with a proof.
pub fn run(input: &Input) -> Result<Cost, String> {
    let arity = input.arity;
    let mut draft = TheoryDraft::new();
    let sort = draft.sort("node").map_err(text)?;
    let node = draft.base(sort).map_err(text)?;
    let mut relation = draft.prop().map_err(text)?;
    for _ in 0..arity {
        relation = draft.arrow(node, relation).map_err(text)?;
    }
    let constant = |draft: &mut TheoryDraft, name: &str, ty| -> Result<TermRef, String> {
        let symbol = draft.symbol(name, ty).map_err(text)?;
        draft.constant(symbol).map_err(text)
    };
    let edge = constant(&mut draft, "edge", relation)?;
    let path = constant(&mut draft, "path", relation)?;
    let mut labels = Vec::new();
    for label in 0..arity - 2 {
        labels.push(constant(&mut draft, &format!("label{label}"), node)?);
    }
    let mut nodes = Vec::new();
    for number in 0..input.nodes {
        nodes.push(constant(&mut draft, &format!("node{number}"), node)?);
    }
    let survey = draft.scope("survey").map_err(text)?;
    let atom = |draft: &mut TheoryDraft, head: TermRef, lead: &[TermRef], ends: [TermRef; 2]| {
        draft.apply(head, &[lead, &ends[..]].concat()).map_err(text)
    };
    for &(from, to) in &input.edges {
        let stated = atom(&mut draft, edge, &labels, [nodes[from], nodes[to]])?;
        let source = SourceRef::new("graph");
        draft
            .claim(Literal::positive(stated), survey, Force::Asserted, source)
            .map_err(text)?;
    }
    for extends in [false, true] {
        let mut variables: Vec<VariableRef> = Vec::new();
        let mut terms: Vec<TermRef> = Vec::new();
        for place in 0..arity + usize::from(extends) {
            let name = format!("v{}x{place}", u8::from(extends));
            let variable = draft.variable(&name, node).map_err(text)?;
            terms.push(draft.reference(variable).map_err(text)?);
            variables.push(variable);
        }
        let (lead, ends) = terms.split_at(arity - 2);
        let (body, head) = if extends {
            let left = atom(&mut draft, path, lead, [ends[0], ends[1]])?;
            let right = atom(&mut draft, edge, lead, [ends[1], ends[2]])?;
            (
                vec![left, right],
                atom(&mut draft, path, lead, [ends[0], ends[2]])?,
            )
        } else {
            let only = atom(&mut draft, edge, lead, [ends[0], ends[1]])?;
            (
                vec![only],
                atom(&mut draft, path, lead, [ends[0], ends[1]])?,
            )
        };
        let body: Vec<Literal> = body.into_iter().map(Literal::positive).collect();
        draft
            .rule(&variables, &body, Literal::positive(head))
            .map_err(text)?;
    }
    let goal = atom(&mut draft, path, &labels, [nodes[0], nodes[input.far]])?;
    let question = draft.query(goal).map_err(text)?;
    let engine = Engine::new(HostGrant {
        resource: WIDE,
        scopes: ScopeGrant::Any,
    });
    let theory = engine
        .prepare(&draft, &Selection::signed_rules())
        .map_err(text)?;
    let started = Instant::now();
    let report = engine.investigate(
        &theory,
        &request(question, WIDE.steps),
        &Cancellation::new(),
    );
    let micros = started.elapsed().as_micros();
    if report.information != Information::Supported {
        return Err(format!(
            "the attempt ended as {:?} and {:?}",
            report.evaluation, report.information
        ));
    }
    let attempt = report.attempt.ok_or("the report holds no attempt")?;
    let evidence: Evidence = report.proof.ok_or("the report holds no proof")?;
    let Body::Derivation(derivation) = &evidence.body else {
        return Err("the proof is no derivation".to_string());
    };
    let bytes = derivation.steps.iter().map(|step| match step {
        Step::Claim(_) => 5,
        Step::Rule {
            substitution,
            premises,
            ..
        } => 5 + 4 * (substitution.len() + premises.len()) as u64,
    });
    let bytes = bytes.sum();
    // The least ceiling under which the check passes is the work of the
    // check.
    let (mut low, mut high) = (0, attempt.work.steps);
    engine
        .verify(&theory, &request(question, high), &evidence)
        .map_err(text)?;
    while low < high {
        let middle = low + (high - low) / 2;
        if engine
            .verify(&theory, &request(question, middle), &evidence)
            .is_ok()
        {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    Ok(Cost {
        steps: attempt.work.steps,
        checking: low,
        proof: derivation.steps.len() as u64,
        bytes,
        micros,
    })
}
