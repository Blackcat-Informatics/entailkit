// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What an attempt keeps for a later one, and the chase that fills it.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_chase::{State, certify, chase};
use entailkit_core::{Amounts, Quantity, bytes_of};
use entailkit_datalog::{Halt, Materialization};
use entailkit_evidence::{
    Aside, Body, Charge, Chase, Meter, Stop, TerminationCertificate, Unsupported, proof_size,
};
use entailkit_ir::{PreparedTheory, Query, ScopeId};
use entailkit_kernel::{Inputs, Refusal, check_termination};

use crate::engine::halt;

/// The facts of the attempts on one question, or of the runs of one
/// materialization, so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Held {
    /// The facts the question or the output depends on, in a theory with no
    /// existential rule.
    Facts(Materialization),
    /// The chase of a theory with an existential rule.
    Chase(Box<Chased>),
}

impl Held {
    /// What the first attempt or the first run starts from.
    pub(crate) fn new(theory: &PreparedTheory, premises: &[ScopeId]) -> Self {
        if theory.existential_rule().is_none() {
            return Self::Facts(Materialization::default());
        }
        Self::Chase(Box::new(Chased {
            selection: premises.into(),
            certificate: None,
            state: State::default(),
        }))
    }

    /// The memory that [`Held::new`] requests.
    pub(crate) fn opening(theory: &PreparedTheory, premises: &[ScopeId]) -> u64 {
        match theory.existential_rule() {
            None => 0,
            Some(_) => bytes_of::<Chased>(1) + bytes_of::<ScopeId>(premises.len()),
        }
    }

    /// The facts held.
    pub(crate) fn facts(&self) -> u64 {
        match self {
            Self::Facts(facts) => facts.facts(),
            Self::Chase(chased) => chased.state.facts(),
        }
    }

    /// The memory of what is held, as [`Quantity::Memory`] counts it: the
    /// facts, and for a chase its scopes and its certificate.
    pub(crate) fn memory(&self) -> u64 {
        match self {
            Self::Facts(facts) => facts.memory(),
            Self::Chase(chased) => chased.memory(),
        }
    }

    /// What an attempt that takes this over holds from its start.
    pub(crate) fn amounts(&self) -> Amounts {
        Amounts::default()
            .with(Quantity::Facts, self.facts())
            .with(Quantity::Memory, self.memory())
    }

    /// Whether an attempt over some scopes continues it. Facts are
    /// maintained under another selection and a chase is not.
    pub(crate) fn continues(&self, premises: &[ScopeId]) -> bool {
        match self {
            Self::Facts(_) => true,
            Self::Chase(chased) => *chased.selection == *premises,
        }
    }
}

/// Checks that what an attempt holds from its start is within its ceilings.
pub(crate) fn opened(meter: &mut dyn Meter) -> Result<(), Stop> {
    let mut quantities = Quantity::ALL.into_iter();
    quantities.try_for_each(|quantity| meter.hold(quantity, 0))
}

/// A chase over one selection of scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chased {
    selection: Box<[ScopeId]>,
    /// The certificate the checker accepted. It is present exactly when the
    /// state has begun.
    pub(crate) certificate: Option<TerminationCertificate>,
    pub(crate) state: State,
}

impl Chased {
    fn memory(&self) -> u64 {
        let certificate = self.certificate.as_ref();
        bytes_of::<Self>(1)
            + bytes_of::<ScopeId>(self.selection.len())
            + certificate.map_or(0, TerminationCertificate::memory)
            + self.state.memory()
    }

    /// Chases the whole theory of a question.
    pub(crate) fn answer(
        &mut self,
        inputs: &Inputs<'_>,
        meter: &mut dyn Meter,
    ) -> Result<Vec<Body>, Halt> {
        ground(inputs.theory, &inputs.question, meter)?;
        // The evidence names its snapshot beside the chase.
        meter.hold(Quantity::ProofBytes, proof_size(0, 1))?;
        meter.hold(Quantity::Memory, bytes_of::<Body>(1) + bytes_of::<Chase>(1))?;
        let question = Some(&inputs.question);
        let chase = self.close(inputs.theory, question, inputs.premises, meter)?;
        Ok(vec![Body::Chase(Box::new(chase))])
    }

    /// Chases a whole theory, for a question or for its rows. No pass runs
    /// before the checker accepts the certificate that the chase ends.
    ///
    /// The first check of the certificate is charged to
    /// [`Charge::Checking`] for a question. For the rows it is part of the
    /// reading. An attempt that continues a chase checks the held certificate again.
    /// That is part of what every such attempt reads, so it is charged to
    /// [`Charge::Reading`].
    ///
    /// The chase is held as memory at [`Chase::memory`].
    pub(crate) fn close(
        &mut self,
        theory: &PreparedTheory,
        question: Option<&Query>,
        premises: &[ScopeId],
        meter: &mut dyn Meter,
    ) -> Result<Chase, Halt> {
        let read = |held: &TerminationCertificate, meter: &mut dyn Meter| -> Result<_, Refusal> {
            check_termination(theory, premises, held, &mut Aside::new(meter))
        };
        let certificate = if let Some(held) = &self.certificate {
            read(held, meter).map_err(halt)?;
            held
        } else {
            let found = certify(theory, premises, meter)?;
            let checked = match question {
                Some(_) => check_termination(theory, premises, &found, meter),
                None => read(&found, meter),
            };
            checked.map_err(halt)?;
            self.certificate.insert(found)
        };
        let state = &mut self.state;
        let chase = chase(theory, question, premises, certificate, state, meter);
        // The certificate, the reading of the theory and the opening of pass
        // zero are one step, so what each attempt repeats is accounted for.
        if !self.state.begun()
            && let Some(dropped) = self.certificate.take()
        {
            let bytes = dropped.memory();
            drop(dropped);
            meter.release(Quantity::Memory, bytes);
        }
        chase
    }
}

/// Refuses a question with an argument that is no constant.
fn ground(theory: &PreparedTheory, question: &Query, meter: &mut dyn Meter) -> Result<(), Halt> {
    let arguments = theory.arguments(question.goal)?;
    meter.attribute(Charge::Reading);
    meter.reserve(arguments.len() as u64)?;
    for (position, &argument) in (0_u32..).zip(arguments) {
        if theory.operand(argument, 0)?.is_none() {
            let atom = question.occurrence;
            return Err(Unsupported::Operand { atom, position }.into());
        }
    }
    Ok(())
}
