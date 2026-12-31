// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The materialization of a graph under an entailment regime.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_contract::{
    Contract, Envelopes, EpistemicEnvelope, ResourceEnvelope, Selection, ValueEnvelope,
};
use entailkit_core::{Amounts, Digest, Quantity, Scratch, SourcePath, bytes_of};
use entailkit_datalog::Halt;
use entailkit_entailment::{
    Boundary, Clash, Datatype, Matched, Profile, Program, Results, Rule, Tally, Triple, Triples,
    Unread, same_graph,
};
use entailkit_evidence::{
    Charge, Chase, Closure, Completeness, Evaluation, Information, Meter, Preservation, Spend,
    Stop, Work,
};
use entailkit_ir::{PreparedTheory, Unprepared, compile};
use entailkit_kernel::{Closed, Refusal, check_chase, check_closure};
use entailkit_session::{Cancellation, Carried, Ledger};

use crate::engine::{BY_CHASE, ENGINE, Engine, Faults, STRATEGY, budgets, halt, invalid};
use crate::held::{Held, Open, opened};
use crate::partial::{PartialFacts, StratumStatus};
use crate::rejection::{Cause, Rejection};
use crate::report::{Input, Unverified};
use crate::request::RequestError;

mod rif;
pub use rif::{RifContinuation, RifMaterialized, RifReport};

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
    /// and the rules, or `None` when the run stopped before admitting
    /// or recognizing the graph. The order of the graph does not change it.
    pub snapshot: Option<Digest>,
    /// The identity of the contract the rules are read under, which is that
    /// of [`Selection::signed_rules`].
    pub contract: Digest,
    /// The ceilings the request set.
    pub budget: ResourceEnvelope,
    /// The work of reading, evaluation and checking in this run.
    pub work: Work,
    /// Every step of the runs this one continues, those of a stopped output
    /// included. It is zero for a run that continues none.
    pub carried: Work,
    /// Every step this run took, by charge. The step ceiling bounds its
    /// total and `carried` together.
    pub spend: Spend,
    /// The most of each quantity that this run held at one time. The joins
    /// include those of the runs it continues.
    pub peak: Amounts,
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
    /// certificate that a chase of its rules ends, searches, builds its
    /// evidence, checks it and delivers the output, in this order, so the
    /// rest of this charge and every later one remain. A run that continues
    /// this one reads and checks its certificate again, and builds its
    /// evidence from the start.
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
    /// Whether the result covers [`Profile::fragment`]. A complete
    /// result delivers the selected projection of the checked closure or
    /// a checked OWL RL refusal. Inspect `clash` before using the output.
    /// Absence of a clash makes no claim of unrestricted consistency.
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
    /// The checked false head of a refused OWL RL materialization.
    /// Such a run returns a certificate and no RDF output.
    pub clash: Option<Clash>,
    /// Typed triple steps on the checked paths to the false head, in
    /// derivation order. Empty when there is no clash.
    pub matched: Vec<Matched<'a>>,
    /// The rules of the regime that did not run.
    pub unrun: &'static [Rule],
    /// Each `rdf:_n` whose axioms the run asserted: those the graph names,
    /// as a predicate or inside a triple term too. The regime has the axioms
    /// of every other `rdf:_n` as well. The output leaves out those axioms
    /// and everything that follows only from them, which can be a triple
    /// that names no `rdf:_n`: with `rdf:type rdfs:range K`, the triple
    /// `rdfs:ContainerMembershipProperty rdf:type K` is in the output only
    /// if the graph names some `rdf:_n`. The list is empty for a profile with
    /// no axiom of an `rdf:_n`, and for a run that stopped before it read or
    /// recognized its graph.
    pub members: Vec<&'a str>,
    /// Each datatype with its [finite restriction](Datatype::restriction).
    /// Empty outside D and OWL RL.
    pub datatype_map: &'static [Datatype],
    /// Literal objects and admitted values in a checked D or OWL RL result.
    pub datatypes: Option<Boundary>,
    /// Where the triples of the output come from, with the count of each
    /// rule and of the conclusions withheld. On a clash only the counts of
    /// claims and rules apply. The run projects no rows.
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
    /// The checked violation to which the report refers, if any.
    pub clash: Option<Clash>,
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
    /// The most memory that [`Grounds::identity`] requests.
    fn naming(&self) -> u64 {
        match self {
            Self::Closure(closure) => closure.naming(),
            Self::Chase(chase) => chase.naming(),
        }
    }

    /// The content identity of the closure or the chase.
    fn identity(&self, theory: &PreparedTheory) -> Result<Digest, Halt> {
        let identity = match self {
            Self::Closure(closure) => closure.identity(theory),
            Self::Chase(chase) => chase.identity(theory),
        };
        identity.map_err(Halt::Failed)
    }
}

/// What a later run continues from: the facts that the runs of one
/// materialization derived, and the steps they took.
///
/// [`Engine::resume_materialization`] takes it with the graph and the
/// profile of the run that returned it. It borrows the triples of that run
/// for `'g`, which is what binds it to the graph, so a stop reads no triple.
/// A run that stopped before its theory was admitted leaves only its steps,
/// and a later run reads the graph from the start. Any other owns the
/// admitted theory, because its facts name the terms of that preparation. It
/// is a value of one process and has no stored form. Holding one proves
/// nothing: a resumed run checks its whole result.
#[derive(Debug)]
pub struct MaterializationContinuation<'g, 'a> {
    profile: Profile,
    pub(crate) kept: Kept<'g, 'a>,
}

/// What the runs of one materialization leave to a later one.
#[derive(Debug)]
pub(crate) struct Kept<'g, 'a> {
    /// The steps and the joins of the runs so far.
    carried: Carried,
    /// The graph of the first run. Every later run reads this one.
    graph: &'g [Triple<'a>],
    begun: Option<Box<Begun<'a>>>,
}

impl<'a> MaterializationContinuation<'_, 'a> {
    /// The RDF term of a constant from the partial record. Before
    /// admission and for terms with no RDF spelling this returns `None`.
    /// A witness is separate from these constants. Only a completed
    /// materialization assigns it a blank node label.
    ///
    /// # Errors
    ///
    /// Returns a term store error for a handle outside the admitted theory.
    pub fn rdf_term(
        &self,
        term: crate::TermId,
    ) -> Result<Option<crate::entailment::Term<'a>>, crate::TermError> {
        self.kept.rdf_term(term)
    }

    /// The admitted theory of the partial facts, or `None` before
    /// admission. Its rules, claims and terms give the meaning of each
    /// number and digest in the record.
    #[must_use]
    pub fn theory(&self) -> Option<&PreparedTheory> {
        self.kept.theory()
    }

    /// The profile the runs so far ran under.
    #[must_use]
    pub const fn profile(&self) -> Profile {
        self.profile
    }

    /// The snapshot identity of the admitted theory, or `None` when no run
    /// admitted it.
    #[must_use]
    pub fn snapshot(&self) -> Option<Digest> {
        self.kept.theory().map(PreparedTheory::snapshot)
    }

    /// The steps the runs so far took. A resumed run starts its account from
    /// it.
    #[must_use]
    pub const fn work(&self) -> Work {
        self.kept.carried.work
    }
}

/// An admitted materialization with the facts so far.
#[derive(Debug)]
struct Begun<'a> {
    program: Program<'a>,
    theory: PreparedTheory,
    held: Held,
}

impl<'a> Begun<'a> {
    /// The members for the report of a run that continues this one. Its
    /// steps are reserved before the list is copied.
    fn listed(&self, meter: &mut dyn Meter) -> Result<Vec<&'a str>, Stop> {
        meter.reserve(self.program.members().len() as u64)?;
        listed(&self.program, meter)
    }

    /// The memory of what is held besides the facts.
    fn memory(&self) -> u64 {
        let owned = bytes_of::<Self>(1).saturating_add(self.program.memory());
        owned.saturating_add(self.theory.memory())
    }
}

/// The members of a program for a report, whose memory is held before they
/// are copied.
fn listed<'a>(program: &Program<'a>, meter: &mut dyn Meter) -> Result<Vec<&'a str>, Stop> {
    let members = program.members();
    meter.hold(Quantity::Memory, bytes_of::<&str>(members.len()))?;
    Ok(members.into())
}

impl<'g, 'a> Kept<'g, 'a> {
    /// What a stopped run leaves.
    fn of(graph: &'g [Triple<'a>], mut begun: Option<Box<Begun<'a>>>, meter: &Account) -> Self {
        if let Some(started) = &mut begun {
            started.held.discard_unopened();
        }
        let joins = meter.ledger.levels().held().of(Quantity::Joins);
        Self {
            carried: Carried {
                work: meter.ledger.work(),
                held: Amounts::default().with(Quantity::Joins, joins),
            },
            graph,
            begun,
        }
    }

    fn rdf_term(
        &self,
        term: crate::TermId,
    ) -> Result<Option<crate::entailment::Term<'a>>, crate::TermError> {
        let Some(begun) = &self.begun else {
            return Ok(None);
        };
        begun.program.rdf_term(&begun.theory, term)
    }

    fn theory(&self) -> Option<&PreparedTheory> {
        self.begun.as_ref().map(|begun| &begun.theory)
    }

    /// The facts that a stopped run left here, or `None` when the run ended
    /// in another way. `rules` is the identity of its rule contract.
    fn partial(
        &self,
        evaluation: &Evaluation,
        run: Option<&Run>,
        rules: Digest,
    ) -> Option<PartialFacts<'_>> {
        let (Evaluation::Stopped(_), Some(run)) = (evaluation, run) else {
            return None;
        };
        let begun = run.snapshot.and(self.begun.as_ref());
        Some(PartialFacts::stopped(
            begun.map(|begun| &begun.held),
            run.snapshot,
            begun.map(|begun| begun.theory.program()),
            rules,
            self.carried.work,
            self.carried.held.of(Quantity::Joins),
        ))
    }

    /// What a run that continues from here takes over.
    pub(crate) fn taken(&self) -> Carried {
        let kept = self.begun.as_ref().map(|begun| {
            let terms = begun.theory.terms().bytes();
            let amounts = begun.held.amounts();
            let memory = amounts.of(Quantity::Memory).saturating_add(begun.memory());
            amounts
                .with(Quantity::TermBytes, terms)
                .with(Quantity::Memory, memory)
        });
        let joins = self.carried.held.of(Quantity::Joins);
        Carried {
            work: self.carried.work,
            held: kept.unwrap_or_default().with(Quantity::Joins, joins),
        }
    }
}

/// The result of a materialization.
#[derive(Debug)]
pub struct Materialized<'g, 'a> {
    /// The triples of the closure, the graph included. Each is listed once
    /// in content order. When a term has several spellings of a language
    /// tag that differ only in ASCII case, the output borrows the
    /// lexicographically least spelling for that term. The value owns
    /// the labels of its blank nodes. It is `None` for a run that did not end
    /// with a checked closure. See [`Materialized::partial`] for supported
    /// facts of a stopped run.
    pub triples: Option<Triples<'a>>,
    /// The evidence of a checked closure or a checked refusal.
    pub certificate: Option<Certificate>,
    /// What the run did.
    pub report: MaterializationReport<'a>,
    /// What a later run continues from. It is present when the run stopped,
    /// and when a resumed run was refused, which returns the continuation it
    /// was given.
    pub continuation: Option<MaterializationContinuation<'g, 'a>>,
}

impl Materialized<'_, '_> {
    /// The coverage of the output stratum, or `None` when the run was
    /// refused or failed.
    #[must_use]
    pub fn stratum_status(&self) -> Option<StratumStatus> {
        coverage(self.certificate.as_ref(), self.partial())
    }

    /// The facts of a stopped run in the vocabulary of the admitted theory.
    /// Read their constants from [`MaterializationContinuation::theory`].
    /// Until the run admits or recognizes the graph, the view withholds
    /// the snapshot, program and rows. The continuation still binds the graph. A complete or refused
    /// run has no partial result.
    #[must_use]
    pub fn partial(&self) -> Option<PartialFacts<'_>> {
        let kept = &self.continuation.as_ref()?.kept;
        let report = &self.report;
        kept.partial(&report.evaluation, report.run.as_ref(), report.rules)
    }
}

impl Engine {
    /// Returns the RDF projection of the checked closure for the selected
    /// fragment. The report counts conclusions that RDF syntax excludes,
    /// including types and equalities with a literal subject under D
    /// or OWL RL. A false head under OWL RL returns a checked refusal.
    /// The report names its rule, proof step and matched terms. The RDF
    /// output and the continuation are absent.
    ///
    /// The graph, the axioms and the rules of the profile are admitted as
    /// one theory. The evaluator of [`Engine::investigate`] derives its
    /// least model, or chases it when a rule of the profile creates a node.
    /// The checker accepts the result only when no triple is missing and a
    /// step concludes every triple. The checker calls no search. A triple of
    /// the output that the graph does not state is an axiom or a conclusion.
    ///
    /// The blank nodes of the graph keep their labels. The label of a new
    /// blank node is a function of the rule, of the terms the node was
    /// created for and of the labels of the graph, and differs from every
    /// label of the graph. It is scoped to this output: a materialization of
    /// the output creates further nodes that are equivalent to these.
    ///
    /// The step ceiling bounds reading, evaluation, checking and the output
    /// together. The run stops at the first reservation that would pass it
    /// or another ceiling of the regime, and at the first after
    /// `cancellation` is set. A stopped run is incomplete. It exposes
    /// [`Materialized::partial`], reports what remains and returns a continuation for
    /// [`Engine::resume_materialization`]. The admission of the
    /// theory is bounded by its size and by the step ceiling of the host
    /// grant, as in [`Engine::prepare`], and its steps are not charged to
    /// the run. The terms it states are held against the ceiling on term
    /// bytes of the regime.
    ///
    /// A graph that is no RDF 1.2 graph, an ill-typed object in the D
    /// or OWL RL fragment, ceilings above the host grant and
    /// a theory above a size ceiling give a report with the diagnostics and
    /// no output.
    #[must_use]
    pub fn materialize<'g, 'a>(
        &self,
        graph: &'g [Triple<'a>],
        regime: &Regime,
        cancellation: &Cancellation,
    ) -> Materialized<'g, 'a> {
        let resource = &regime.resource;
        conclude(
            regime,
            self.start(&regime.profile, resource, graph, cancellation),
        )
    }

    /// Continues a stopped materialization of a graph.
    ///
    /// `graph` and the profile of `regime` are those of the run that
    /// returned the continuation. The continuation borrows the triples of that
    /// run, so the same slice is recognized without a read of a triple. Any
    /// other slice is compared with it, as part of the reading and under
    /// the ceilings of this run. The run then continues
    /// from the facts of the continuation, builds its evidence, and the
    /// checker reads the whole of it. The output, the counts, the snapshot
    /// and the closure identity are those of a run that was never
    /// interrupted. The steps differ, and [`Run::carried`] states those of
    /// the earlier runs.
    ///
    /// The steps the continuation records count toward the step ceiling, so
    /// it bounds every run of the chain together. The chain advances only
    /// when the ceiling exceeds that record by the reading and the next whole
    /// step.
    ///
    /// Ceilings above the host grant, ceilings below the size of the admitted
    /// theory, another profile and another graph give an invalid report that
    /// returns the continuation unchanged. A graph with the same triples in
    /// another order is another graph. This also holds for a continuation of
    /// a run that stopped before its theory was admitted. A run that stops in
    /// the comparison returns the continuation too.
    #[must_use]
    pub fn resume_materialization<'g, 'a>(
        &self,
        graph: &'g [Triple<'a>],
        regime: &Regime,
        continuation: MaterializationContinuation<'g, 'a>,
        cancellation: &Cancellation,
    ) -> Materialized<'g, 'a> {
        let MaterializationContinuation { profile, kept } = continuation;
        let other = (profile != regime.profile).then_some(RequestError::OtherProfile);
        let resource = &regime.resource;
        let (ran, kept) =
            self.resume_run(&regime.profile, resource, graph, kept, other, cancellation);
        let mut done = conclude(regime, ran);
        if let Some(kept) = kept {
            done.continuation = Some(MaterializationContinuation { profile, kept });
        }
        done
    }

    /// Runs a materialization from the start.
    fn start<'g, 'a, L: Lawful<'a>>(
        &self,
        laws: &L,
        resource: &ResourceEnvelope,
        graph: &'g [Triple<'a>],
        cancellation: &Cancellation,
    ) -> Ran<'g, 'a, L::Rule> {
        let mut meter = Account::carrying(resource, Carried::default(), cancellation);
        let mut read = Read::of(graph);
        let mut begun: Option<Box<Begun<'a>>> = None;
        let admitted = self.permitted(resource, &mut read);
        let end = admitted
            .and_then(|contract| {
                opened(&mut meter)?;
                self.begin(laws, resource, &contract, &mut meter, &mut read)
            })
            .and_then(|started| finish::<L>(begun.insert(started), &mut meter));
        Ran {
            read,
            end,
            begun,
            meter,
        }
    }

    /// Continues what earlier runs left. A run that is refused, which it is
    /// for the fault `other`, returns what it was given.
    fn resume_run<'g, 'a, L: Lawful<'a>>(
        &self,
        laws: &L,
        resource: &ResourceEnvelope,
        graph: &'g [Triple<'a>],
        kept: Kept<'g, 'a>,
        other: Option<RequestError>,
        cancellation: &Cancellation,
    ) -> (Ran<'g, 'a, L::Rule>, Option<Kept<'g, 'a>>) {
        let mut meter = Account::carrying(resource, kept.taken(), cancellation);
        let mut read = Read::of(kept.graph);
        let admitted = self.permitted(resource, &mut read).and_then(|contract| {
            other.map_or(Ok(()), |other| Err(foreign(other)))?;
            fits(resource, &kept)?;
            Ok(contract)
        });
        let Kept {
            carried,
            graph: first,
            mut begun,
        } = kept;
        let end = admitted.and_then(|contract| {
            read.recognizes(graph, &mut meter)?;
            if let Some(started) = &mut begun {
                read.snapshot = Some(started.theory.snapshot());
                read.members = started.listed(&mut meter)?;
                return finish::<L>(started, &mut meter);
            }
            let started = self.begin(laws, resource, &contract, &mut meter, &mut read)?;
            finish::<L>(begun.insert(started), &mut meter)
        });
        let refused = matches!(end, Err(End::Rejected(_)));
        let (begun, kept) = if refused {
            let graph = first;
            let kept = Kept {
                carried,
                graph,
                begun,
            };
            (None, Some(kept))
        } else {
            (begun, None)
        };
        let ran = Ran {
            read,
            end,
            begun,
            meter,
        };
        (ran, kept)
    }

    /// Checks the evidence of a materialization again.
    ///
    /// The check reads the theory and the grounds of the certificate and
    /// nothing else, under the step ceiling of the host grant. It shows
    /// that the rows are exactly the triples that follow from that theory,
    /// up to the choice of the new blank nodes. For OWL RL this checks
    /// the whole violation table and the reported clash, including its
    /// absence. The returned statement names [`Program::root`].
    ///
    /// # Errors
    ///
    /// Returns [`Unverified::Mismatch`] with the first obligation the
    /// certificate fails, and [`Unverified::Stopped`] when the check passes the
    /// step ceiling.
    pub fn verify_closure(&self, certificate: &Certificate) -> Result<Closed, Unverified> {
        let resource = self.grant().resource;
        let quantities = resource.quantities();
        let mut ledger = Ledger::new(resource.steps, quantities, &Cancellation::new());
        opened(&mut ledger).map_err(Refusal::Stopped)?;
        let Certificate {
            theory,
            grounds,
            clash,
        } = certificate;
        let checked = accept(theory, grounds, &mut ledger)?;
        let expected = match grounds {
            Grounds::Closure(closure) => {
                Program::clash(theory, closure, &mut ledger).map_err(|e| match e {
                    Halt::Stopped(stop) => Unverified::Stopped(stop),
                    Halt::Failed(err) => Unverified::Mismatch(err),
                    Halt::Unsupported(part) => {
                        Unverified::Mismatch(crate::Mismatch::Unsupported(part))
                    }
                })?
            }
            Grounds::Chase(_) => None,
        };
        if *clash != expected {
            return Err(Unverified::Mismatch(crate::Mismatch::Conclusion));
        }
        Ok(checked)
    }

    /// Checks the ceilings of a regime against the host grant, and resolves
    /// the contract the rules are read under.
    fn permitted(
        &self,
        resource: &ResourceEnvelope,
        read: &mut Read<'_, '_>,
    ) -> Result<Contract, End> {
        let faults = self.grant().check(&Envelopes {
            resource: *resource,
            epistemic: EpistemicEnvelope::default(),
            value: ValueEnvelope::default(),
        });
        let contract = Selection::signed_rules().resolve();
        let contract = contract.map_err(|faults| rejected(faults, Cause::Contract))?;
        read.contract = Some(contract.identity());
        if faults.is_empty() {
            Ok(contract)
        } else {
            Err(rejected(faults, Cause::Contract))
        }
    }

    /// Reads a graph and admits the theory it states. A run that continues
    /// another gives the identity of the graph of that one. What was read
    /// before an end stays in `read`.
    fn begin<'a, L: Lawful<'a>>(
        &self,
        laws: &L,
        resource: &ResourceEnvelope,
        contract: &Contract,
        meter: &mut dyn Meter,
        read: &mut Read<'_, 'a>,
    ) -> Result<Box<Begun<'a>>, End> {
        let mut program = laws
            .program(read.graph, meter)
            .map_err(|unread| match unread {
                Unread::Stopped(stop) => stop.into(),
                Unread::Faults(faults) => Rejection::charged(faults, Cause::Graph, meter)
                    .map_or_else(End::from, End::Rejected),
            })?;
        read.members = listed(&program, meter)?;
        let ceilings = ResourceEnvelope {
            steps: self.grant().resource.steps,
            ..*resource
        };
        let theory = compile(program.draft(), contract, &ceilings, meter);
        let theory = theory.map_err(|unprepared| match unprepared {
            Unprepared::Stopped(stop) => stop.into(),
            Unprepared::Faults(faults) => Rejection::charged(faults, Cause::Theory, meter)
                .map_or_else(End::from, End::Rejected),
        })?;
        program.admitted(meter);
        meter.hold(Quantity::Memory, bytes_of::<Begun<'_>>(1))?;
        read.snapshot = Some(theory.snapshot());
        let held = Held::new(&theory, Program::SCOPES.into_iter());
        Ok(Box::new(Begun {
            program,
            theory,
            held,
        }))
    }
}

/// Closes an admitted theory from the facts so far, checks the closure and
/// reads the output from it.
fn finish<'a, L: Lawful<'a>>(
    begun: &mut Begun<'a>,
    meter: &mut dyn Meter,
) -> Result<Done<'a, L::Rule>, End> {
    let theory = &begun.theory;
    let grounds = match begun.held.open(meter)? {
        Open::Facts(facts) => Grounds::Closure(Program::derive(theory, facts, meter)?),
        Open::Chase(chased, refusals) => {
            let premises = Program::premises(theory);
            meter.hold(Quantity::Memory, bytes_of::<Chase>(1))?;
            Grounds::Chase(Box::new(
                chased.close(theory, None, &premises, refusals, meter)?,
            ))
        }
    };
    let closed = accept(theory, &grounds, meter).map_err(halt)?;
    meter.release(Quantity::Memory, closed.memory());
    drop(closed);
    let results = L::results(&begun.program, theory, &grounds, meter)?;
    let mut scratch = Scratch::default();
    scratch.hold(grounds.naming(), meter)?;
    let identity = grounds.identity(theory)?;
    scratch.end(meter);
    Ok(Done {
        results,
        identity,
        grounds,
    })
}

/// Checks that the theory of a continuation is within the ceilings.
fn fits(resource: &ResourceEnvelope, kept: &Kept<'_, '_>) -> Result<(), End> {
    let mut faults = Faults::new();
    if let Some(begun) = &kept.begun {
        budgets(&begun.theory, resource, &mut faults);
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(End::Rejected(Rejection::new(faults)))
    }
}

/// The end of a run whose continuation is not of its graph and its profile.
fn foreign(error: RequestError) -> End {
    let fault = invalid(SourcePath::root().field("continuation"), error);
    End::Rejected(Rejection::new(vec![fault]))
}

/// The coverage of the output of a run, by its evidence or its partial facts.
/// The evidence of a clash comes with no output.
fn coverage(
    certificate: Option<&Certificate>,
    partial: Option<PartialFacts<'_>>,
) -> Option<StratumStatus> {
    match certificate {
        Some(held) => held.clash.is_none().then_some(StratumStatus::Complete),
        None => partial.map(|partial| partial.status),
    }
}

/// Checks the grounds of a materialization against its theory.
fn accept(
    theory: &PreparedTheory,
    grounds: &Grounds,
    meter: &mut dyn Meter,
) -> Result<Closed, Refusal> {
    if Program::creates_nodes(theory) != matches!(grounds, Grounds::Chase(_)) {
        return Err(crate::Mismatch::Foreign.into());
    }
    let relation = Program::root(theory)?;
    let premises = Program::premises(theory);
    match grounds {
        Grounds::Closure(closure) => check_closure(theory, relation, &premises, closure, meter),
        Grounds::Chase(chase) => check_chase(theory, relation, &premises, chase, meter),
    }
}

/// What a run read before it ended.
struct Read<'g, 'a> {
    contract: Option<Digest>,
    snapshot: Option<Digest>,
    members: Vec<&'a str>,
    graph: &'g [Triple<'a>],
}

impl<'g, 'a> Read<'g, 'a> {
    const fn of(graph: &'g [Triple<'a>]) -> Self {
        Self {
            contract: None,
            snapshot: None,
            members: Vec::new(),
            graph,
        }
    }

    /// Checks that what a run takes over is within its ceilings and that
    /// `given` is its graph.
    fn recognizes(&self, given: &[Triple<'a>], meter: &mut dyn Meter) -> Result<(), End> {
        opened(meter)?;
        if same_graph(given, self.graph, meter)? {
            Ok(())
        } else {
            Err(foreign(RequestError::OtherGraph))
        }
    }
}

/// What a run that ended with a checked closure returns.
struct Done<'a, R> {
    results: Results<'a, R>,
    identity: Digest,
    grounds: Grounds,
}

/// A run that ended, before its result is stated.
struct Ran<'g, 'a, R> {
    read: Read<'g, 'a>,
    end: Result<Done<'a, R>, End>,
    /// The admitted theory of a run that had one.
    begun: Option<Box<Begun<'a>>>,
    meter: Account,
}

/// Where the rules of a materialization come from.
trait Lawful<'a> {
    /// What names a rule in the counts.
    type Rule;

    /// Reads a graph under the rules.
    fn program(&self, graph: &[Triple<'a>], meter: &mut dyn Meter) -> Result<Program<'a>, Unread>;

    /// Reads the output from grounds that the checker accepted.
    fn results(
        program: &Program<'a>,
        theory: &PreparedTheory,
        grounds: &Grounds,
        meter: &mut dyn Meter,
    ) -> Result<Results<'a, Self::Rule>, Halt>;
}

impl<'a> Lawful<'a> for Profile {
    type Rule = Rule;

    fn program(&self, graph: &[Triple<'a>], meter: &mut dyn Meter) -> Result<Program<'a>, Unread> {
        Program::read(*self, graph, meter)
    }

    fn results(
        program: &Program<'a>,
        theory: &PreparedTheory,
        grounds: &Grounds,
        meter: &mut dyn Meter,
    ) -> Result<Results<'a>, Halt> {
        match grounds {
            Grounds::Closure(closure) => program.results(theory, closure, meter),
            Grounds::Chase(chase) => program.chased(theory, chase, meter),
        }
    }
}

/// Why a run ended with no closure.
enum End {
    Rejected(Rejection),
    Halted(Halt),
}

impl From<Stop> for End {
    fn from(stop: Stop) -> Self {
        Self::Halted(Halt::Stopped(stop))
    }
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
    carried: Work,
}

impl Account {
    /// Opens the account of a run that continues earlier work.
    fn carrying(
        resource: &ResourceEnvelope,
        carried: Carried,
        cancellation: &Cancellation,
    ) -> Self {
        let (steps, quantities) = (resource.steps, resource.quantities());
        Self {
            ledger: Ledger::carrying(steps, quantities, carried, cancellation),
            charge: Charge::Reading,
            carried: carried.work,
        }
    }
}

impl Meter for Account {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        self.ledger.reserve(steps)
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop> {
        self.ledger.hold(quantity, amount)
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        self.ledger.release(quantity, amount);
    }

    fn attribute(&mut self, charge: Charge) {
        self.charge = charge;
        self.ledger.attribute(charge);
    }
}

/// What a run was given and what it used. A run whose request was not
/// admitted has none.
fn account(
    resource: &ResourceEnvelope,
    strategy: &'static str,
    read: &Read<'_, '_>,
    meter: &Account,
) -> Option<Run> {
    let spend = meter.ledger.spend();
    read.contract.map(|contract| Run {
        snapshot: read.snapshot,
        contract,
        budget: *resource,
        work: spend.work(),
        carried: meter.carried,
        peak: meter.ledger.levels().peak(),
        spend,
        strategy,
        engine: ENGINE,
    })
}

/// The report of a run before its end is read.
fn initial<'a>(
    profile: Profile,
    run: Option<&Run>,
    members: Vec<&'a str>,
) -> MaterializationReport<'a> {
    MaterializationReport {
        input: Input::Valid,
        evaluation: Evaluation::Completed,
        completeness: Completeness::Unknown,
        preservation: Preservation::Exact,
        information: Information::NotEvaluated,
        profile,
        rules: profile.identity(),
        clash: None,
        matched: Vec::new(),
        unrun: profile.unrun(),
        members,
        datatype_map: profile.datatype_map(),
        datatypes: None,
        tally: None,
        unfinished: None,
        closure: None,
        run: run.copied(),
    }
}

/// The result of a run under a profile.
fn conclude<'g, 'a>(regime: &Regime, ran: Ran<'g, 'a, Rule>) -> Materialized<'g, 'a> {
    let Ran {
        read,
        end,
        begun,
        meter,
    } = ran;
    let profile = regime.profile;
    let strategy = if profile.creates_nodes() {
        BY_CHASE
    } else {
        STRATEGY
    };
    let run = account(&regime.resource, strategy, &read, &meter);
    let mut report = initial(profile, run.as_ref(), read.members);
    let (mut triples, mut certificate, mut continuation) = (None, None, None);
    match end {
        Ok(done) => {
            report.completeness = Completeness::Complete {
                fragment: profile.fragment(),
            };
            report.tally = Some(done.results.tally);
            report.datatypes = done.results.datatypes;
            report.closure = Some(done.identity);
            report.clash = done.results.clash;
            report.matched = done.results.matched;
            if report.clash.is_none() {
                triples = Some(done.results.triples);
            }
            let grounds = done.grounds;
            certificate = begun.map(|begun| Certificate {
                theory: begun.theory,
                grounds,
                clash: report.clash,
            });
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
            continuation = Some(MaterializationContinuation {
                profile,
                kept: Kept::of(read.graph, begun, &meter),
            });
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
        continuation,
    }
}
