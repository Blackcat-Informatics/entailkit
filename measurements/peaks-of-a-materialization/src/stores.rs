// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The two store sizes and the peak up to evidence in the chase.

use std::collections::BTreeMap;

use entailkit::entailment::{Term, Triple, Triples};
use entailkit::{Amounts, Cancellation, Quantity, Regime, Run, Selection, Stop};
use entailkit_chase::{State, certify, chase};
use entailkit_datalog::{Halt, Materialization};
use entailkit_entailment::Program;
use entailkit_evidence::{Aside, Meter, Refusals};
use entailkit_ir::{PreparedTheory, compile};
use entailkit_kernel::check_termination;
use entailkit_relations::Records;
use entailkit_session::Ledger;

use crate::Result;

/// Read and compile the program as the engine does.
pub(crate) fn admitted<'a>(
    graph: &[Triple<'a>],
    regime: Regime,
    meter: &mut dyn Meter,
) -> Result<(Program<'a>, PreparedTheory)> {
    let contract = Selection::signed_rules()
        .resolve()
        .map_err(|errors| format!("contract refused: {errors:?}"))?;
    let mut program = Program::read(regime.profile, graph, meter)
        .map_err(|error| format!("graph refused: {error:?}"))?;
    let theory = compile(program.draft(), &contract, &regime.resource, meter)
        .map_err(|error| format!("theory refused: {error:?}"))?;
    program.admitted(meter);
    Ok((program, theory))
}

/// Replay the checked run up to the same stop, keeping access to its facts.
pub(crate) fn search(
    graph: &[Triple<'_>],
    regime: Regime,
    prefix: &Run,
    stop: Stop,
) -> Result<(u64, u64)> {
    let mut ledger = Ledger::new(
        prefix.budget.steps,
        regime.resource.quantities(),
        &Cancellation::new(),
    );
    let meter: &mut dyn Meter = &mut ledger;
    let (_program, theory) = admitted(graph, regime, meter)?;
    if Some(theory.snapshot()) != prefix.snapshot {
        return Err("expected the same theory".into());
    }
    if !Program::creates_nodes(&theory) {
        let mut state = Materialization::default();
        let result = Program::derive(&theory, &mut state, meter);
        if result.err() != Some(Halt::Stopped(stop))
            || ledger.spend() != prefix.spend
            || state.facts() != prefix.peak.of(Quantity::Facts)
        {
            return Err("Datalog and public run differ at the evidence boundary".into());
        }
        return Ok((ledger.levels().peak().of(Quantity::Memory), state.memory()));
    }
    let premises = Program::premises(&theory);
    let certificate = certify(&theory, &premises, &mut Refusals::default(), meter)
        .map_err(|error| format!("certification failed: {error:?}"))?;
    check_termination(&theory, &premises, &certificate, &mut Aside::new(meter))?;
    let mut state = State::default();
    let result = chase(&theory, None, &premises, &certificate, &mut state, meter);
    if result.err() != Some(Halt::Stopped(stop))
        || ledger.spend() != prefix.spend
        || state.facts() != prefix.peak.of(Quantity::Facts)
    {
        return Err("chase and public run differ at the evidence boundary".into());
    }
    Ok((ledger.levels().peak().of(Quantity::Memory), state.memory()))
}

/// Build the compact relation outside the measured operations.
pub(crate) fn rows(triples: &Triples<'_>) -> Result<(u64, u64)> {
    let mut ids = BTreeMap::new();
    let mut id = |term| -> Result<u32> {
        let key = match term {
            Term::Iri(iri) => (0_u8, iri),
            Term::Blank(label) => (1, label),
            Term::Literal(literal)
                if literal.datatype == crate::graph::STRING
                    && literal.language.is_none()
                    && literal.direction.is_none() =>
            {
                (2, literal.lexical)
            }
            _ => return Err("unexpected literal or triple term in the closure".into()),
        };
        let next = u32::try_from(ids.len())?;
        Ok(*ids.entry(key).or_insert(next))
    };
    let mut ledger = Ledger::new(u64::MAX, Amounts::UNBOUNDED, &Cancellation::new());
    let meter: &mut dyn Meter = &mut ledger;
    let mut records = Records::new(3);
    for triple in triples.iter() {
        let row = [
            id(triple.subject)?,
            id(Term::Iri(triple.predicate))?,
            id(triple.object)?,
        ];
        records.push(&row, meter)?;
    }
    let sorted = records.sort(meter)?;
    let (run, _) = sorted.run(
        &[],
        0,
        &mut |group, _| -> Result<u64> {
            let [single] = group else {
                return Err("expected one record per output triple".into());
            };
            Ok(*single)
        },
        meter,
    )?;
    if run.rows() != triples.len() as u64 {
        return Err("row count differs from checked output".into());
    }
    // The enterprise schema names xsd:string as a range. The dictionary
    // therefore already counts the single literal datatype as an IRI.
    let text = ids.keys().map(|(_, name)| name.len() as u64).sum();
    Ok((run.memory(), text))
}
