// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What an attempt keeps for a later one, and the chase that fills it.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_chase::{State, certify, chase};
use entailkit_datalog::{Halt, Materialization};
use entailkit_evidence::{Aside, Body, Charge, Meter, TerminationCertificate, Unsupported};
use entailkit_ir::{PreparedTheory, Query, ScopeId};
use entailkit_kernel::{Inputs, check_termination};

use crate::engine::halt;

/// The facts of the attempts on one question so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Held {
    /// The facts the question depends on, in a theory with no existential
    /// rule.
    Facts(Materialization),
    /// The chase of a theory with an existential rule.
    Chase(Box<Chased>),
}

impl Held {
    /// What the first attempt on a question starts from.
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

    /// Whether an attempt over some scopes continues it. Facts are
    /// maintained under another selection and a chase is not.
    pub(crate) fn continues(&self, premises: &[ScopeId]) -> bool {
        match self {
            Self::Facts(_) => true,
            Self::Chase(chased) => *chased.selection == *premises,
        }
    }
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
    /// Chases the whole theory of a question. No pass runs before the
    /// checker accepts the certificate that the chase ends.
    ///
    /// An attempt that continues a chase checks the held certificate again.
    /// That is part of what every such attempt reads, so it is charged to
    /// [`Charge::Reading`].
    pub(crate) fn close(
        &mut self,
        inputs: &Inputs<'_>,
        meter: &mut dyn Meter,
    ) -> Result<Vec<Body>, Halt> {
        let (theory, premises) = (inputs.theory, inputs.premises);
        ground(theory, &inputs.question, meter)?;
        let certificate = if let Some(held) = &self.certificate {
            check_termination(theory, premises, held, &mut Aside::new(meter)).map_err(halt)?;
            held
        } else {
            let found = certify(theory, premises, meter)?;
            check_termination(theory, premises, &found, meter).map_err(halt)?;
            self.certificate.insert(found)
        };
        let chase = chase(
            theory,
            Some(&inputs.question),
            premises,
            certificate,
            &mut self.state,
            meter,
        );
        // The certificate, the reading of the theory and the opening of pass
        // zero are one step, so what each attempt repeats is accounted for.
        if !self.state.begun() {
            self.certificate = None;
        }
        Ok(vec![Body::Chase(Box::new(chase?))])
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
