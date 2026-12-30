// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Closed first-order sentences evaluated in a supplied finite structure.
//!
//! A host states a structure and its sentences in a [`FiniteInput`].
//! [`Engine::read_structure`] checks it, [`Engine::evaluate_sentences`] finds
//! and checks the truth value of each sentence, and
//! [`Engine::verify_sentence`] checks one [`Strategy`] again.
//!
//! A value concerns the one structure. A true sentence need not follow from
//! a theory that the structure satisfies, and a false one need not
//! contradict it.

use alloc::vec::Vec;

use entailkit_contract::{Envelopes, EpistemicEnvelope, ResourceEnvelope, ValueEnvelope};
use entailkit_core::{Amounts, Digest, grow};
use entailkit_evidence::{Charge, Completeness, Information, Meter, Preservation, Spend, Stop};
use entailkit_kernel::check_sentence;
use entailkit_session::{Cancellation, Ledger};
use entailkit_theories::evaluate;

use crate::engine::{ENGINE, Engine, Faults, fits};
use crate::rejection::{Cause, Rejection};
use crate::report::Input;

pub use entailkit_evidence::{SATISFACTION, Strategy, StrategyFault};
pub use entailkit_ir::finite::{
    Argument, Carrier, FiniteFault, FiniteInput, Formula, Name, Relation, Structure, Unstructured,
    Variable,
};
pub use entailkit_kernel::{Binding, Unsettled, Valuation};

/// The fragment that a complete evaluation covers.
pub const SENTENCES: &str = "closed sentences of classical first-order logic with equality over finite nonempty sorts, with an element for every name and an extension for every relation, and with no function symbol and no unexpanded definition";

/// The procedure that evaluates a sentence.
const STRATEGY: &str = "evaluation from the outside, left at the first part that settles a value";

/// A sentence with its checked truth value and the evidence for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    /// What the checker established.
    pub valuation: Valuation,
    /// The strategy it accepted.
    pub strategy: Strategy,
}

/// How an evaluation of sentences ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    /// The request was refused, so nothing was evaluated.
    Inapplicable,
    /// Every sentence has a checked value.
    Completed,
    /// The evaluation stopped at a ceiling or on cancellation. This is
    /// neither value of the sentence in progress.
    Stopped(Stop),
    /// The checker refused a strategy that the evaluation proposed. This is
    /// a fault of the engine and never a value.
    Failed(StrategyFault),
}

/// What an evaluation of the sentences of a structure did.
///
/// The fields `input`, `evaluation`, `completeness`, `preservation` and
/// `information` are the five independent fields of a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentenceReport {
    /// Whether the ceilings were admitted.
    pub input: Input,
    /// How the evaluation ended.
    pub evaluation: Ending,
    /// Whether every sentence of the structure has a checked value.
    pub completeness: Completeness,
    /// How a value transfers to the admitted sentence.
    pub preservation: Preservation,
    /// Always [`Information::NotEvaluated`]: a value in one structure
    /// decides nothing about what follows from a theory.
    pub information: Information,
    /// The identity of the interpretation.
    pub structure: Digest,
    /// The sentences with a checked value, in the order of the structure
    /// from its first. After a stop its length is the position of the first
    /// sentence without one.
    pub settled: Vec<Settled>,
    /// The ceilings the request set.
    pub budget: ResourceEnvelope,
    /// The steps taken, by charge.
    pub spend: Spend,
    /// The most of each quantity that was held at one time.
    pub peak: Amounts,
    /// The procedure that evaluated the sentences.
    pub strategy: &'static str,
    /// The engine that ran.
    pub engine: &'static str,
}

impl Engine {
    /// Checks a finite structure with sentences and returns it for
    /// evaluation.
    ///
    /// The input is admitted under the ceilings of the host grant, which
    /// bound its source units, its expanded occurrences, the steps of the
    /// check and its memory. The structure borrows the input.
    ///
    /// # Errors
    ///
    /// Returns [`Unstructured::Faults`] with a diagnostic for each fault: an
    /// empty domain, a name without an element, a relation without an
    /// extension, an element outside its domain, a wrong arity or sort, a
    /// free variable, a position that names nothing, a repeated name, a
    /// function symbol, an unexpanded definition or a ceiling on the size.
    /// Returns [`Unstructured::Stopped`] when the check stops at a ceiling or
    /// on cancellation.
    pub fn read_structure<'a>(
        &self,
        input: FiniteInput<'a>,
        cancellation: &Cancellation,
    ) -> Result<Structure<'a>, Unstructured<Stop>> {
        let resource = self.grant().resource;
        let mut ledger = Ledger::new(resource.steps, resource.quantities(), cancellation);
        let meter: &mut dyn Meter = &mut ledger;
        Structure::read(input, &resource, meter)
    }

    /// Finds the truth value of each sentence of a structure, in order.
    ///
    /// Each value is reported only after the checker accepted the strategy
    /// for it. The ceilings of `resource` bound the evaluation, the checks
    /// and the evidence of all sentences together. An evaluation that stops
    /// keeps the values that were checked before the stop. A `resource` above
    /// the host grant or below the size of the structure is refused.
    #[must_use]
    pub fn evaluate_sentences(
        &self,
        structure: &Structure<'_>,
        resource: &ResourceEnvelope,
        cancellation: &Cancellation,
    ) -> SentenceReport {
        let mut ledger = Ledger::new(resource.steps, resource.quantities(), cancellation);
        let mut settled = Vec::new();
        let (mut input, mut completeness) = (Input::Valid, Completeness::Incomplete);
        let mut preservation = Preservation::Exact;
        let evaluation = match self.permits(structure, resource) {
            Err(rejection) => {
                input = Input::Invalid(rejection);
                completeness = Completeness::Unknown;
                preservation = Preservation::Inapplicable;
                Ending::Inapplicable
            }
            Ok(()) => match settle(structure, &mut settled, &mut ledger) {
                Ok(()) => {
                    let fragment = SENTENCES;
                    completeness = Completeness::Complete { fragment };
                    Ending::Completed
                }
                Err(Unsettled::Stopped(stop)) => Ending::Stopped(stop),
                Err(Unsettled::Fault(fault)) => {
                    completeness = Completeness::Unknown;
                    Ending::Failed(fault)
                }
            },
        };
        SentenceReport {
            input,
            evaluation,
            completeness,
            preservation,
            information: Information::NotEvaluated,
            structure: structure.identity(),
            settled,
            budget: *resource,
            spend: ledger.spend(),
            peak: ledger.levels().peak(),
            strategy: STRATEGY,
            engine: ENGINE,
        }
    }

    /// Checks a strategy for the sentence at a position of a structure
    /// again, under the ceilings of the host grant.
    ///
    /// The check evaluates nothing. It answers every move against the
    /// strategy and compares each atom it reaches with the structure.
    ///
    /// # Errors
    ///
    /// Returns [`Unsettled::Fault`] with the first obligation the strategy
    /// fails, and [`Unsettled::Stopped`] when the check passes a ceiling.
    pub fn verify_sentence(
        &self,
        structure: &Structure<'_>,
        sentence: u32,
        strategy: &Strategy,
    ) -> Result<Valuation, Unsettled> {
        let resource = self.grant().resource;
        let quantities = resource.quantities();
        let mut ledger = Ledger::new(resource.steps, quantities, &Cancellation::new());
        check_sentence(structure, sentence, strategy, &mut ledger)
    }

    /// Checks ceilings against the host grant and the size of a structure.
    fn permits(
        &self,
        structure: &Structure<'_>,
        resource: &ResourceEnvelope,
    ) -> Result<(), Rejection> {
        let broader = self.grant().check(&Envelopes {
            resource: *resource,
            epistemic: EpistemicEnvelope::default(),
            value: ValueEnvelope::default(),
        });
        let broader = broader.into_iter();
        let mut faults: Faults = broader
            .map(|fault| fault.map_cause(Cause::Contract))
            .collect();
        let size = (structure.source_units(), structure.expanded_occurrences());
        fits(size, resource, &mut faults);
        if faults.is_empty() {
            Ok(())
        } else {
            Err(Rejection::new(faults))
        }
    }
}

/// Evaluates and checks each sentence and lists it once it is checked.
fn settle(
    structure: &Structure<'_>,
    settled: &mut Vec<Settled>,
    meter: &mut dyn Meter,
) -> Result<(), Unsettled> {
    for (position, _) in (0_u32..).zip(structure.sentences()) {
        let strategy = evaluate(structure, position, meter)?;
        let valuation = check_sentence(structure, position, &strategy, meter)?;
        meter.attribute(Charge::Output);
        meter.reserve(1)?;
        grow(settled, 1, meter)?;
        settled.push(Settled {
            valuation,
            strategy,
        });
    }
    Ok(())
}
