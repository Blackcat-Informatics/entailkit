// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The materialization of a graph under an entailment regime.

use alloc::boxed::Box;
use alloc::vec::Vec;

use entailkit_chase::{State, certify, chase};
use entailkit_contract::{
    Envelopes, EpistemicEnvelope, ResourceEnvelope, Selection, ValueEnvelope,
};
use entailkit_core::Digest;
use entailkit_datalog::Halt;
use entailkit_entailment::{Profile, Program, Results, Rule, Tally, Triple, Triples, Unread};
use entailkit_evidence::{
    Aside, Charge, Chase, Closure, Completeness, Evaluation, Information, Meter, Preservation,
    Spend, Stop, Work,
};
use entailkit_ir::{PreparedTheory, compile};
use entailkit_kernel::{Closed, Refusal, check_chase, check_closure, check_termination};
use entailkit_session::{Cancellation, Ledger};

use crate::engine::{BY_CHASE, ENGINE, Engine, STRATEGY, halt};
use crate::rejection::{Cause, Rejection};
use crate::report::{Input, Unverified};

/// What a materialization runs and the most it may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Regime {
    /// The regime and the rules that run under it.
    pub profile: Profile,
    /// The ceilings of the run. `source_units` and `expanded_occurrences`
    /// bound the theory that the graph states, with the axioms and the
    /// rules in it.
    pub resource: ResourceEnvelope,
}

/// The identities and the work of one materialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// The snapshot identity of the theory that holds the graph, the axioms
    /// and the rules, or `None` when the run stopped before it was
    /// admitted. The order of the graph does not change it.
    pub snapshot: Option<Digest>,
    /// The identity of the contract the rules are read under, which is that
    /// of [`Selection::signed_rules`].
    pub contract: Digest,
    /// The ceilings the request set.
    pub budget: ResourceEnvelope,
    /// The work of reading, evaluation and checking.
    pub work: Work,
    /// Every step the run took, by charge.
    pub spend: Spend,
    /// The procedure that derived the closure.
    pub strategy: &'static str,
    /// The engine that ran.
    pub engine: &'static str,
}

/// A run that stopped, and what remains of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unfinished {
    /// Why the run stopped.
    pub stop: Stop,
    /// The work that was in progress. A run reads the graph, with the
    /// certificate that a chase of its rules ends, searches,
    /// builds its evidence, checks it and delivers the output, in this
    /// order, so the rest of this charge and every later one remain.
    pub charge: Charge,
}

/// What a materialization did and how much of its regime the output covers.
///
/// The fields `input`, `evaluation`, `completeness`, `preservation` and
/// `information` are the five independent fields of a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializationReport<'a> {
    /// Whether the graph and the ceilings were admitted.
    pub input: Input,
    /// How the run ended.
    pub evaluation: Evaluation,
    /// Whether the output is every triple of the fragment it names, besides
    /// the conclusions that `tally` counts as withheld. The fragment is
    /// [`Profile::fragment`], which names what it leaves out of the regime:
    /// it covers nothing about the terms inside a triple term and does not
    /// state that the graph is consistent. It is complete only when the
    /// checker accepted the closure and the output was delivered.
    pub completeness: Completeness,
    /// How the closure of the evaluated theory transfers to the graph.
    pub preservation: Preservation,
    /// Always [`Information::NotEvaluated`]: a materialization is asked no
    /// question. The absence of a triple decides no negation.
    pub information: Information,
    /// The regime and the rules that ran.
    pub profile: Profile,
    /// The identity of the rule contract, which is [`Profile::identity`].
    pub rules: Digest,
    /// The rules of the regime that did not run.
    pub unrun: &'static [Rule],
    /// Each `rdf:_n` whose axioms the run asserted: those the graph names,
    /// as a predicate or inside a triple term too. The regime has the axioms
    /// of every other `rdf:_n` as well. The output leaves out those axioms
    /// and everything that follows only from them, which can be a triple
    /// that names no `rdf:_n`: with `rdf:type rdfs:range K`, the triple
    /// `rdfs:ContainerMembershipProperty rdf:type K` is in the output only
    /// if the graph names some `rdf:_n`. The list is empty for a profile with
    /// no axiom of an `rdf:_n`.
    pub members: Vec<&'a str>,
    /// Where the triples of the output come from, with the count of each
    /// rule and of the conclusions withheld. It is present exactly when the
    /// output is.
    pub tally: Option<Tally>,
    /// What remains of a run that stopped.
    pub unfinished: Option<Unfinished>,
    /// The content identity of the closure or the chase that the
    /// certificate holds, when the output is present.
    pub closure: Option<Digest>,
    /// The identities and the work of the run, or `None` when none ran.
    pub run: Option<Run>,
}

/// The evidence of a materialization: the theory that holds the graph, the
/// axioms and the rules, and what shows that the rows are those of its
/// closure.
///
/// The fields are open to inspection, and holding a certificate proves
/// nothing. [`Engine::verify_closure`] checks it.
#[derive(Debug)]
pub struct Certificate {
    /// The theory.
    pub theory: PreparedTheory,
    /// The rows, with the steps that conclude each.
    pub grounds: Grounds,
}

/// What shows that the rows of a materialization are those that follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grounds {
    /// The closure of a theory whose rules create no node.
    Closure(Closure),
    /// The chase of a theory with a rule that creates a node, with the
    /// certificate that the chase ends. It names no question.
    Chase(Box<Chase>),
}

impl Grounds {
    /// The content identity of the closure or the chase.
    fn identity(&self, theory: &PreparedTheory) -> Result<Digest, Halt> {
        let identity = match self {
            Self::Closure(closure) => closure.identity(theory),
            Self::Chase(chase) => chase.identity(theory),
        };
        identity.map_err(Halt::Failed)
    }
}

/// The result of a materialization.
#[derive(Debug)]
pub struct Materialized<'a> {
    /// The triples of the closure, the graph included. Terms are compared by
    /// their text, so two triples that differ only in the case of a language
    /// tag are both listed, although RDF 1.2 takes them as one. Each is
    /// listed once, in an
    /// order that follows their content. The value owns the labels of its
    /// blank nodes. It is `None` for a run that did
    /// not end with a checked closure: no part of a closure is returned.
    pub triples: Option<Triples<'a>>,
    /// The evidence of the closure, when `triples` is present.
    pub certificate: Option<Certificate>,
    /// What the run did.
    pub report: MaterializationReport<'a>,
}

impl Engine {
    /// Returns every triple that follows from a graph under a regime, with
    /// a report of what ran.
    ///
    /// The graph, the axioms and the rules of the profile are admitted as
    /// one theory. The evaluator of [`Engine::investigate`] derives its
    /// least model, or chases it when a rule of the profile creates a node.
    /// The checker accepts the result only when no triple
    /// is missing and a step concludes every triple. The checker calls
    /// no search. A triple of the output that the graph does not state is
    /// an axiom or a conclusion.
    ///
    /// The blank nodes of the graph keep their labels. The label of a new
    /// blank node is a function of the rule, of the terms the node was
    /// created for and of the labels of the graph, and differs from every
    /// label of the graph. It is scoped to this output: a materialization of
    /// the output creates further nodes that are equivalent to these.
    ///
    /// The step ceiling bounds reading, evaluation, checking and the output
    /// together. The run stops at the first reservation that would pass it,
    /// and at the first after `cancellation` is set. A stopped run returns no
    /// triple, is incomplete and reports what remains. The admission of the
    /// theory is bounded by its size and by the step ceiling of the host
    /// grant, as in [`Engine::prepare`], and is not charged to the run.
    ///
    /// A graph that is no RDF 1.2 graph, ceilings above the host grant and
    /// a theory above a size ceiling give a report with the diagnostics and
    /// no output.
    #[must_use]
    pub fn materialize<'a>(
        &self,
        graph: &[Triple<'a>],
        regime: &Regime,
        cancellation: &Cancellation,
    ) -> Materialized<'a> {
        let mut meter = Account {
            ledger: Ledger::new(regime.resource.steps, cancellation),
            charge: Charge::Reading,
        };
        let mut read = Read::default();
        let ran = self.run_regime(graph, regime, &mut meter, &mut read);
        conclude(regime, read, ran, &meter)
    }

    /// Checks the evidence of a materialization again.
    ///
    /// The check reads the theory and the grounds of the certificate and
    /// nothing else, under the step ceiling of the host grant. It shows
    /// that the rows are exactly the triples that follow from that theory,
    /// up to the choice of the new blank nodes.
    ///
    /// # Errors
    ///
    /// Returns [`Unverified::Mismatch`] with the first obligation the
    /// certificate fails, and [`Unverified::Stopped`] when the check passes the
    /// step ceiling.
    pub fn verify_closure(&self, certificate: &Certificate) -> Result<Closed, Unverified> {
        let mut ledger = Ledger::new(self.grant().resource.steps, &Cancellation::new());
        Ok(accept(certificate, &mut ledger)?)
    }

    /// Runs a materialization. What it read before it ended stays in
    /// `read`.
    fn run_regime<'a>(
        &self,
        graph: &[Triple<'a>],
        regime: &Regime,
        meter: &mut dyn Meter,
        read: &mut Read<'a>,
    ) -> Result<Done<'a>, End> {
        let faults = self.grant().check(&Envelopes {
            resource: regime.resource,
            epistemic: EpistemicEnvelope::default(),
            value: ValueEnvelope::default(),
        });
        let contract = Selection::signed_rules().resolve();
        let contract = contract.map_err(|faults| rejected(faults, Cause::Contract))?;
        read.contract = Some(contract.identity());
        if !faults.is_empty() {
            return Err(rejected(faults, Cause::Contract));
        }
        let program =
            Program::read(regime.profile, graph, meter).map_err(|unread| match unread {
                Unread::Stopped(stop) => End::Halted(Halt::Stopped(stop)),
                Unread::Faults(faults) => rejected(faults, Cause::Graph),
            })?;
        read.members = program.members().into();
        let ceilings = ResourceEnvelope {
            steps: self.grant().resource.steps,
            ..regime.resource
        };
        let theory = compile(program.draft(), &contract, &ceilings)
            .map_err(|faults| rejected(faults, Cause::Theory))?;
        read.snapshot = Some(theory.snapshot());
        let grounds = if Program::creates_nodes(&theory) {
            Grounds::Chase(Box::new(close(&theory, meter)?))
        } else {
            Grounds::Closure(Program::derive(&theory, meter)?)
        };
        let certificate = Certificate { theory, grounds };
        accept(&certificate, meter).map_err(halt)?;
        let theory = &certificate.theory;
        let results = match &certificate.grounds {
            Grounds::Closure(closure) => program.results(theory, closure, meter)?,
            Grounds::Chase(chase) => program.chased(theory, chase, meter)?,
        };
        Ok(Done {
            results,
            identity: certificate.grounds.identity(theory)?,
            certificate,
        })
    }
}

/// Chases a theory with a rule that creates a node. No pass runs before the
/// checker accepts the certificate that the chase ends, and the check of it
/// is part of the reading.
fn close(theory: &PreparedTheory, meter: &mut dyn Meter) -> Result<Chase, Halt> {
    let premises = Program::premises(theory);
    let certificate = certify(theory, &premises, meter)?;
    check_termination(theory, &premises, &certificate, &mut Aside::new(meter)).map_err(halt)?;
    let mut state = State::default();
    chase(theory, None, &premises, &certificate, &mut state, meter)
}

/// Checks a certificate against its own theory.
fn accept(certificate: &Certificate, meter: &mut dyn Meter) -> Result<Closed, Refusal> {
    let theory = &certificate.theory;
    let relation = Program::relation(theory)?;
    let premises = Program::premises(theory);
    match &certificate.grounds {
        Grounds::Closure(closure) => check_closure(theory, relation, &premises, closure, meter),
        Grounds::Chase(chase) => check_chase(theory, relation, &premises, chase, meter),
    }
}

/// What a run read before it ended.
#[derive(Default)]
struct Read<'a> {
    contract: Option<Digest>,
    snapshot: Option<Digest>,
    members: Vec<&'a str>,
}

/// What a run that ended with a checked closure returns.
struct Done<'a> {
    results: Results<'a>,
    identity: Digest,
    certificate: Certificate,
}

/// Why a run ended with no closure.
enum End {
    Rejected(Rejection),
    Halted(Halt),
}

impl From<Halt> for End {
    fn from(halt: Halt) -> Self {
        Self::Halted(halt)
    }
}

/// The end of a run whose input was refused.
fn rejected<C>(faults: Vec<entailkit_core::Diagnostic<C>>, cause: fn(C) -> Cause) -> End {
    End::Rejected(Rejection::lift(faults, cause))
}

/// The ledger of a run with the charge in progress.
struct Account {
    ledger: Ledger,
    charge: Charge,
}

impl Meter for Account {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        self.ledger.reserve(steps)
    }

    fn attribute(&mut self, charge: Charge) {
        self.charge = charge;
        self.ledger.attribute(charge);
    }
}

/// The result of a run.
fn conclude<'a>(
    regime: &Regime,
    read: Read<'a>,
    ran: Result<Done<'a>, End>,
    meter: &Account,
) -> Materialized<'a> {
    let spend = meter.ledger.spend();
    let profile = regime.profile;
    let run = read.contract.map(|contract| Run {
        snapshot: read.snapshot,
        contract,
        budget: regime.resource,
        work: spend.work(),
        spend,
        strategy: if profile.creates_nodes() {
            BY_CHASE
        } else {
            STRATEGY
        },
        engine: ENGINE,
    });
    let mut report = MaterializationReport {
        input: Input::Valid,
        evaluation: Evaluation::Completed,
        completeness: Completeness::Unknown,
        preservation: Preservation::Exact,
        information: Information::NotEvaluated,
        profile,
        rules: profile.identity(),
        unrun: profile.unrun(),
        members: read.members,
        tally: None,
        unfinished: None,
        closure: None,
        run,
    };
    let (mut triples, mut certificate) = (None, None);
    match ran {
        Ok(done) => {
            report.completeness = Completeness::Complete {
                fragment: profile.fragment(),
            };
            report.tally = Some(done.results.tally);
            report.closure = Some(done.identity);
            triples = Some(done.results.triples);
            certificate = Some(done.certificate);
        }
        Err(End::Rejected(rejection)) => {
            report.input = Input::Invalid(rejection);
            report.evaluation = Evaluation::Inapplicable;
            report.preservation = Preservation::Inapplicable;
            report.run = None;
        }
        Err(End::Halted(Halt::Stopped(stop))) => {
            report.evaluation = Evaluation::Stopped(stop);
            report.completeness = Completeness::Incomplete;
            let charge = meter.charge;
            report.unfinished = Some(Unfinished { stop, charge });
        }
        Err(End::Halted(Halt::Unsupported(part))) => {
            report.evaluation = Evaluation::Unsupported(part);
            report.preservation = Preservation::Inapplicable;
        }
        Err(End::Halted(Halt::Failed(mismatch))) => {
            report.evaluation = Evaluation::Failed(mismatch);
        }
    }
    Materialized {
        triples,
        certificate,
        report,
    }
}
