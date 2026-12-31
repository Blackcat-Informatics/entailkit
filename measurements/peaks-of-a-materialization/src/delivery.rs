// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The memory of the two parts of delivery: constructing the triples and
//! naming the certificate.

use std::fmt;

use entailkit::entailment::Triple;
use entailkit::{Cancellation, Charge, Digest, Quantity, Regime, Run, Stop};
use entailkit_chase::{State, certify, chase};
use entailkit_datalog::Materialization;
use entailkit_entailment::Program;
use entailkit_evidence::{Aside, Meter, Refusals};
use entailkit_kernel::{check_chase, check_closure, check_termination};
use entailkit_session::Ledger;

use crate::Result;
use crate::stores::admitted;

/// The bytes live when a part begins, the most it adds to them at one time,
/// and the bytes live when it ends.
#[derive(Clone, Copy)]
struct Part {
    entry: u64,
    added: u64,
    exit: u64,
}

impl fmt::Display for Part {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}+{}>{}", self.entry, self.added, self.exit)
    }
}

/// The parts of the delivery of a complete run.
pub(crate) struct Delivery {
    construct: Part,
    name: Part,
    /// The bytes of the engine's private containers, which the replay
    /// omits. They are held before the search and through delivery.
    containers: u64,
}

impl fmt::Display for Delivery {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            construct,
            name,
            containers,
        } = self;
        write!(
            formatter,
            "construct={construct} name={name} containers={containers}"
        )
    }
}

/// A ledger that also keeps the most bytes held since a mark.
struct Marked {
    ledger: Ledger,
    entry: u64,
    high: u64,
}

impl Marked {
    fn held(&self) -> u64 {
        self.ledger.levels().held().of(Quantity::Memory)
    }

    fn mark(&mut self) {
        self.entry = self.held();
        self.high = self.entry;
    }

    /// The part since the mark.
    fn part(&self) -> Part {
        Part {
            entry: self.entry,
            added: self.high - self.entry,
            exit: self.held(),
        }
    }
}

impl Meter for Marked {
    fn reserve(&mut self, steps: u64) -> std::result::Result<(), Stop> {
        self.ledger.reserve(steps)
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> std::result::Result<(), Stop> {
        self.ledger.hold(quantity, amount)?;
        self.high = self.high.max(self.held());
        Ok(())
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        self.ledger.release(quantity, amount);
    }

    fn attribute(&mut self, charge: Charge) {
        self.ledger.attribute(charge);
    }

    fn applied(&mut self) {
        self.ledger.applied();
    }
}

/// Replay a complete run through delivery. Require its steps and the identity
/// of its closure, and a peak that is not above its own.
pub(crate) fn delivery(
    graph: &[Triple<'_>],
    regime: Regime,
    whole: &Run,
    closure: Digest,
) -> Result<Delivery> {
    let mut meter = Marked {
        ledger: Ledger::new(
            regime.resource.steps,
            regime.resource.quantities(),
            &Cancellation::new(),
        ),
        entry: 0,
        high: 0,
    };
    let (program, theory) = admitted(graph, regime, &mut meter)?;
    let premises = Program::premises(&theory);
    let relation = Program::root(&theory).map_err(|error| format!("no root: {error:?}"))?;
    let halted = |error| format!("replay halted: {error:?}");
    let (construct, naming, identity);
    // The facts stay live through delivery, as the engine keeps them for a
    // continuation, and so do the triples while the certificate is named.
    let mut facts = Materialization::default();
    let mut state = State::default();
    let _triples;
    if Program::creates_nodes(&theory) {
        let certificate = certify(&theory, &premises, &mut Refusals::default(), &mut meter)
            .map_err(|error| format!("certification failed: {error:?}"))?;
        let mut aside = Aside::new(&mut meter);
        check_termination(&theory, &premises, &certificate, &mut aside)?;
        let chased = chase(
            &theory,
            None,
            &premises,
            &certificate,
            &mut state,
            &mut meter,
        );
        let chased = chased.map_err(halted)?;
        let closed = check_chase(&theory, relation, &premises, &chased, &mut meter)?;
        meter.release(Quantity::Memory, closed.memory());
        meter.mark();
        _triples = program
            .chased(&theory, &chased, &mut meter)
            .map_err(halted)?;
        construct = meter.part();
        meter.mark();
        naming = chased.naming();
        meter.hold(Quantity::Memory, naming)?;
        identity = chased.identity(&theory)?;
    } else {
        let closed = Program::derive(&theory, &mut facts, &mut meter).map_err(halted)?;
        let checked = check_closure(&theory, relation, &premises, &closed, &mut meter)?;
        meter.release(Quantity::Memory, checked.memory());
        meter.mark();
        _triples = program
            .results(&theory, &closed, &mut meter)
            .map_err(halted)?;
        construct = meter.part();
        meter.mark();
        naming = closed.naming();
        meter.hold(Quantity::Memory, naming)?;
        identity = closed.identity(&theory)?;
    }
    meter.release(Quantity::Memory, naming);
    let name = meter.part();
    if identity != closure || meter.ledger.spend() != whole.spend {
        return Err("replay differs from the complete run".into());
    }
    let peak = meter.ledger.levels().peak().of(Quantity::Memory);
    let containers = whole.peak.of(Quantity::Memory).checked_sub(peak);
    Ok(Delivery {
        construct,
        name,
        containers: containers.ok_or("replay exceeds the complete run")?,
    })
}
