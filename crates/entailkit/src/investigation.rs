// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The attempts of one question under one budget.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use entailkit_contract::EpistemicEnvelope;
use entailkit_core::{
    Bound, Diagnostic, Digest, Generation, Kind, Quantity, Segment, SourcePath, bytes_of, grow,
    map_bytes,
};
use entailkit_datalog::{Halt, Proofs};
use entailkit_evidence::{Evaluation, Evidence, Information, Meter, Spend, Stop};
use entailkit_ir::{PreparedTheory, ScopeId};
use entailkit_kernel::{Judgment, Refusal, check};
use entailkit_session::{Balance, Budget, Cancellation, Lease, Ledger, Retained};
use thin_rust_error::{ErrorValue, StructuredError};

use crate::engine::{Delivery, Engine, Settled, Used, conclude, inputs, invalid, premises, run};
use crate::held::Held;
use crate::rejection::{Cause, Rejection};
use crate::report::{Checked, Continuation, Obligations, Report, Unverified};
use crate::request::{Asked, Request, RequestError};

/// Where in an investigation a continuation comes from.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Origin {
    investigation: Generation,
    /// The position of the receipt of the attempt.
    attempt: usize,
    /// Where the facts of the continuation stand, or `None` when it holds
    /// nothing.
    place: Option<Place>,
    /// The memory of the continuation, on the budget of the investigation.
    retained: Retained,
}

impl Origin {
    pub(crate) fn try_clone(&self) -> Result<Self, Stop> {
        Ok(Self {
            retained: self.retained.try_clone()?,
            ..*self
        })
    }
}

/// A point of a route: the state after so many of its steps outside
/// reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    route: usize,
    at: u64,
}

/// The steps from one state under one selection of scopes.
///
/// Evaluation is deterministic, so every attempt that starts from `from`
/// under `toward`, or from a place on the route under `toward`, takes the
/// same steps outside reading, up to the evidence it was asked for. How far
/// the route is paid for is then one number for each kind of evidence,
/// whichever attempts paid.
#[derive(Debug)]
struct Route {
    /// The place the route leaves, or `None` when it starts from nothing.
    from: Option<Place>,
    toward: Box<[ScopeId]>,
    /// The most reading an attempt from nothing paid for.
    reading: u64,
    /// The steps outside reading that are paid for on the way to the
    /// derivations the search kept.
    kept: u64,
    /// The steps outside reading that are paid for on the way to
    /// explanations.
    explained: u64,
    /// The furthest place at which a step was applied to the facts.
    applied: Option<u64>,
}

/// Where an attempt starts and what it was asked for.
struct Start {
    /// Where the facts it continues from stand.
    place: Option<Place>,
    route: usize,
    /// The place on the route.
    at: u64,
    proofs: Proofs,
}

/// What one attempt repeated and added.
struct Progress {
    replayed: u64,
    useful: bool,
    /// Where the facts it leaves stand.
    place: Option<Place>,
}

/// One question, the budget its attempts share and the receipt of each.
///
/// The request an investigation is opened with sets its three limits, and
/// they stay independent. Its ceilings on steps, joins and memory are the
/// aggregate that every attempt, branch and check draws on, and its other
/// ceilings hold for each of them. Its epistemic envelope is the
/// permission boundary: an attempt selects scopes inside it, however many
/// steps are left. Its value envelope and its contract hold for every
/// attempt. An attempt states only which scopes it reads and how many
/// steps it may take.
///
/// Every attempt runs under a lease that is granted before it starts.
/// [`Investigation::begin`] and [`Investigation::extend`] take the lease
/// and return a [`Branch`], and [`Investigation::run`] runs it. A branch is
/// speculative work and is charged whether or not its result is used.
///
/// The steps of an investigation are the admission of its request, the
/// steps of every lease and the statement of a refused lease. Preparation
/// comes before an investigation and is bounded by the host grant. An
/// operation of the [`Engine`] called beside an investigation is charged to
/// its own request. The engine acquires nothing from outside and calls no
/// model, so no charge exists for either.
#[derive(Debug)]
pub struct Investigation<'a> {
    engine: &'a Engine,
    theory: &'a PreparedTheory,
    request: Request,
    id: Generation,
    budget: Budget,
    receipts: Vec<Receipt>,
    routes: Vec<Route>,
    /// The memory of the receipts and the routes, as [`Records`] bounds it.
    records: Retained,
}

/// An admitted attempt that holds its lease and has not run.
///
/// Dropping a branch returns the unspent steps of its lease to the
/// investigation. Its admission stays spent.
#[derive(Debug)]
pub struct Branch {
    investigation: Generation,
    asked: Asked,
    selection: EpistemicEnvelope,
    continuation: Option<Continuation>,
    proofs: Proofs,
    // Release the copied selection and premises before their lease.
    lease: Lease,
}

impl Branch {
    /// Asks the attempt for derivations of least height, as
    /// [`Engine::explain`] gives them. The attempt pays for the evaluation
    /// by height, the levels, their check and their delivery from its
    /// lease.
    #[must_use]
    pub const fn explaining(mut self) -> Self {
        self.proofs = Proofs::LeastHeight;
        self
    }

    /// The steps reserved for the attempt, its admission and the statement
    /// of its end included.
    #[must_use]
    pub const fn lease(&self) -> u64 {
        self.lease.steps()
    }

    /// Gives the lease up without an attempt and returns the continuation
    /// the branch was made from.
    #[must_use]
    pub fn release(self) -> Option<Continuation> {
        self.continuation
    }
}

/// Why no attempt was admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denial {
    /// The budget lacks steps or memory for the lease or its admission,
    /// or the host cancelled. Nothing was decided. [`Stop::quantity`]
    /// identifies a quantity other than steps.
    Stopped(Stop),
    /// The continuation or the selected scopes do not belong to the
    /// investigation.
    Rejected(Rejection),
}

impl fmt::Display for Denial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped(stop) => stop.fmt(formatter),
            Self::Rejected(rejection) => rejection.fmt(formatter),
        }
    }
}

/// An attempt that was not admitted, with the continuation it was asked
/// for.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    /// Why no attempt was admitted.
    pub denial: Denial,
    /// The continuation, unchanged. It is absent for a first attempt.
    pub continuation: Option<Continuation>,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.denial.fmt(formatter)
    }
}

impl core::error::Error for Refused {}

impl StructuredError for Denial {
    thin_rust_error::error_visit! {
        Stopped(stop) => "denial-stopped" { "cause" => Cause(stop) },
        Rejected(rejection) => "denial-rejected" { "cause" => Cause(rejection) },
    }
}

impl StructuredError for Refused {
    thin_rust_error::error_visit! {
        @record self { denial, continuation } => "refused" {
            "cause" => Cause(&self.denial),
            "continuation" => Value(
                self.continuation.as_ref().map_or(ErrorValue::Absent, |c| ErrorValue::Record(c))
            ),
        }
    }
}

/// What one attempt was given, what it spent and what came of it.
///
/// A receipt never changes. A later attempt that stops leaves the answer
/// of an earlier one as it was, under the scopes of that receipt.
///
/// Only an attempt that ran has a receipt. The receipts of an investigation
/// therefore sum to less than its [`Statement`] when other charges exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// The position of the receipt of the attempt this one continued, or
    /// `None` for an attempt that continued none. Branches from one
    /// continuation have one parent.
    pub parent: Option<usize>,
    /// The scopes the attempt read.
    pub selection: EpistemicEnvelope,
    /// The steps reserved for the attempt.
    pub reserved: u64,
    /// The steps the attempt spent, by charge. The rest of `reserved` went
    /// back to the budget.
    pub spent: Spend,
    /// The part of `spent` that reaches a point the investigation had
    /// already paid to reach under the same selection of scopes, whichever
    /// attempt paid.
    ///
    /// The reading of an attempt that continues from facts counts in full,
    /// also where the attempt before it stopped inside its reading.
    /// The reading of an attempt that starts from nothing counts as far as
    /// an earlier attempt from nothing under the selection read. The other
    /// steps count as far as an earlier attempt from the same facts under
    /// the selection went. Once an attempt has built evidence under the
    /// selection, its facts are complete, and all reading, maintenance and
    /// search under it count.
    ///
    /// Two repetitions are not recognized. The first is work repeated under
    /// another selection, but for the reading of an attempt that continues
    /// from facts. The second is work on another route to the selection:
    /// before its facts are complete, an attempt from nothing and one that
    /// moved facts from another selection are not compared, and evidence
    /// that is built again on another route does not count. The evidence of
    /// an attempt that explains its answer repeats only that of an earlier
    /// attempt that explained, and the derivations of any other attempt
    /// repeat only those of its kind.
    pub replayed: u64,
    /// Whether the attempt did new useful work. It delivered evidence that
    /// the investigation had not delivered under the selection, or it moved
    /// the facts or their place in the search beyond where an earlier
    /// attempt on its route had moved them, while the facts of the
    /// selection were not complete.
    pub useful: bool,
    /// How the attempt ended.
    pub evaluation: Evaluation,
    /// What the attempt established.
    pub information: Information,
    /// The content identity of each piece of evidence the attempt
    /// delivered.
    pub evidence: Vec<Digest>,
}

/// The result of one attempt of an investigation.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The report of the attempt. It decides nothing when the attempt
    /// stopped.
    pub report: Report,
    /// The evidence that was checked and paid for before the attempt
    /// stopped, in the order it was checked. It is empty for an attempt
    /// that did not stop, whose evidence is in the report.
    pub surviving: Vec<Checked>,
    /// What the checked evidence decides about each side of the question,
    /// and which obligation is still missing.
    pub obligations: Obligations,
    /// The receipt of the attempt.
    pub receipt: Receipt,
}

/// Whether a quantity was counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Measure {
    /// Nothing counts the quantity. It is not known to be zero.
    NotCounted,
    /// The amount, in bytes, as the account counts it.
    Counted(u64),
}

/// The aggregate account of an investigation.
///
/// The steps spent are the sum of the receipts and of the charges that no
/// receipt holds: the admission of the investigation, the checks of
/// [`Investigation::verify`], what each attempt that was not admitted
/// paid, the admission of each released branch and the stop of the first
/// refused lease. An attempt that was not admitted pays its end, and its
/// admission unless that is what stopped it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Statement {
    /// The steps spent, reserved and remaining.
    pub balance: Balance,
    /// The sum of the replayed steps of every attempt.
    pub replayed: u64,
    /// The number of attempts that did no new useful work, first attempts
    /// included.
    pub idle: usize,
    /// The greatest memory held at one time by the attempts, the checks,
    /// the branches, the continuations and the records of the
    /// investigation together, with the control space of each. The prepared
    /// theory and the evidence that was delivered belong to the host and are
    /// not part of it.
    pub peak_memory: Measure,
    /// The memory held now by every continuation that the investigation
    /// returned and that still exists, each clone and each branch included,
    /// and by its records.
    pub retained_state: Measure,
}

impl<'a> Investigation<'a> {
    /// Opens an investigation of the question of a request.
    ///
    /// The step ceiling of the request becomes the aggregate ceiling, and
    /// the scopes it selects become the most that an attempt may select.
    /// Admission is charged one step for the question, one for each
    /// selected scope and one for each negation operator and each closure
    /// assumption of the contract, here and for every attempt.
    ///
    /// # Errors
    ///
    /// Returns the [`Rejection`] of [`Engine::admit`], or one with
    /// [`RequestError::Unfunded`] when the ceiling on steps does not cover
    /// the admission and a typed stop, or that on memory does not cover the
    /// control space.
    pub fn open(
        engine: &'a Engine,
        theory: &'a PreparedTheory,
        request: Request,
    ) -> Result<Self, Rejection> {
        let resource = request.envelopes.resource;
        engine.vet(theory, &request, (resource, &request.envelopes.epistemic))?;
        let price = admission(&request, &request.envelopes.epistemic);
        let budget =
            Budget::open(resource.steps, resource.quantities(), price).map_err(unfunded)?;
        Ok(Self {
            engine,
            theory,
            request,
            id: Generation::fresh(),
            records: budget.retain(0).map_err(unfunded)?,
            budget,
            receipts: Vec::new(),
            routes: Vec::new(),
        })
    }

    /// Leases `steps` to a first attempt that reads the selected scopes.
    ///
    /// The lease pays for the admission, the attempt, the delivery of its
    /// evidence and the statement of its end. The attempt stops at the
    /// first reservation after `cancellation` is set.
    ///
    /// # Errors
    ///
    /// Returns [`Refused`] with a stop on cancellation or insufficient
    /// steps or memory for the lease or its admission. [`Stop::quantity`]
    /// identifies a quantity other than steps. Returns a rejection for a scope outside
    /// the investigation and for the faults of [`Engine::admit`]. A refused
    /// lease of the budget holds no step. A rejected attempt is charged its
    /// admission and the delivery of the rejection.
    pub fn begin(
        &self,
        selection: &EpistemicEnvelope,
        steps: u64,
        cancellation: &Cancellation,
    ) -> Result<Branch, Box<Refused>> {
        self.branch(None, selection, steps, cancellation)
    }

    /// Leases `steps` more to an attempt that continues an earlier one.
    ///
    /// The attempt starts from the facts of the continuation, as
    /// [`Engine::resume`] does, and takes at most `steps` new steps. A
    /// selection other than that of the earlier attempt withdraws the
    /// claims of the scopes that left, and is refused for a chase. Two
    /// branches from clones of one continuation are two attempts, and each is
    /// charged in full.
    ///
    /// Evidence is no part of a continuation. The attempt that delivers it
    /// builds, checks and delivers it whole, so a chain of extensions ends
    /// only with a lease that covers the admission, the reading and all of
    /// that.
    ///
    /// # Errors
    ///
    /// Returns [`Refused`] as [`Investigation::begin`] does, with the
    /// continuation unchanged. A continuation is rejected with
    /// [`RequestError::StaleSnapshot`] when its theory has another
    /// snapshot, with [`RequestError::Continuation`] when it belongs to
    /// another preparation or another question, with
    /// [`RequestError::Unaccounted`] when this investigation did not run
    /// the attempt that returned it, and with
    /// [`RequestError::ChasedSelection`] when it holds a chase over other
    /// scopes.
    pub fn extend(
        &self,
        continuation: Continuation,
        selection: &EpistemicEnvelope,
        steps: u64,
        cancellation: &Cancellation,
    ) -> Result<Branch, Box<Refused>> {
        self.branch(Some(continuation), selection, steps, cancellation)
    }

    /// Runs the attempt of a branch and records its receipt.
    ///
    /// The report is that of [`Engine::investigate`] or
    /// [`Engine::resume`], or that of [`Engine::explain`] for a branch that
    /// is [`Branch::explaining`], under the ceiling the lease sets, with
    /// every charge of the attempt. Each piece of evidence is paid for right
    /// after its check, one step for each of its entries. An attempt that
    /// stops before a piece is checked and paid for does not deliver it.
    ///
    /// # Errors
    ///
    /// Returns the branch unchanged when another investigation made it.
    pub fn run(&mut self, branch: Branch) -> Result<Outcome, Box<Branch>> {
        if branch.investigation != self.id {
            return Err(Box::new(branch));
        }
        let Branch {
            mut lease,
            asked,
            selection,
            continuation,
            proofs,
            ..
        } = branch;
        let carried = continuation.as_ref().map(Continuation::carried);
        let names = selection.scopes.iter().map(AsRef::as_ref);
        let (state, origin) = continuation.map_or_else(
            || (Held::new(self.theory, names), None),
            |held| (held.state, held.origin),
        );
        let parent = origin.as_ref().map(|origin| origin.attempt);
        let place = origin.as_ref().and_then(|origin| origin.place);
        if let Some(origin) = origin {
            lease.take_over(origin.retained);
        }
        let paid = (Ok(()), Delivery::Priced);
        let ran = run(self.theory, &asked, state, proofs, paid, &mut lease);
        lease.end(matches!(ran.halt, Some(Halt::Stopped(_))));

        let stands = matches!(ran.halt, None | Some(Halt::Stopped(_)));
        let settled = stands.then_some(&ran.settled);
        let checked = settled.map_or(&[][..], |settled| &settled.checked);
        let evidence: Vec<Digest> = checked.iter().map(|checked| checked.identity).collect();
        let obligations = settled.map_or(Obligations::OPEN, Settled::obligations);
        let ledger = lease.ledger();
        let (route, start) = self.route(place, &asked.premises);
        let start = Start {
            place,
            route,
            at: start,
            proofs,
        };
        let progress = self.progress(&start, &selection, &evidence, ledger);
        let spent = lease.spend();
        let used = Used {
            carried: carried.unwrap_or_default(),
            spend: spent,
            peak: lease.ledger().levels().peak(),
        };
        let (mut report, surviving) = conclude(self.theory, &asked, &used, ran);
        if let Some(held) = &mut report.continuation {
            held.origin = Some(Origin {
                investigation: self.id,
                attempt: self.receipts.len(),
                place: progress.place,
                retained: lease.hand_over(held.memory()),
            });
        }
        let receipt = Receipt {
            parent,
            selection,
            reserved: lease.steps(),
            spent,
            replayed: progress.replayed,
            useful: progress.useful,
            evaluation: report.evaluation,
            information: report.information,
            evidence,
        };
        let records = Records::of(&receipt.selection);
        lease.hand_over_to(&mut self.records, records.kept);
        self.receipts.push(receipt.clone());
        Ok(Outcome {
            report,
            surviving,
            obligations,
            receipt,
        })
    }

    /// Checks one piece of evidence as [`Engine::verify`] does, over the
    /// selected scopes, and charges the check to the investigation.
    ///
    /// # Errors
    ///
    /// Returns [`Unverified::Input`] for a scope outside the investigation
    /// and for the faults of [`Engine::admit`], [`Unverified::Mismatch`]
    /// with the first obligation the evidence fails, and
    /// [`Unverified::Stopped`] on cancellation or an exhausted ceiling,
    /// including memory. [`Stop::quantity`] identifies a quantity other than
    /// steps. A check that stopped neither accepts nor refutes the
    /// evidence.
    pub fn verify(
        &self,
        evidence: &Evidence,
        selection: &EpistemicEnvelope,
        steps: u64,
        cancellation: &Cancellation,
    ) -> Result<Judgment, Unverified> {
        let (mut lease, asked) = self
            .admit(None, selection, (steps, 0), cancellation)
            .map_err(|denial| match denial {
                Denial::Stopped(stop) => Unverified::Stopped(stop),
                Denial::Rejected(rejection) => Unverified::Input(rejection),
            })?;
        let found = check(&inputs(self.theory, &asked), evidence, &mut lease);
        lease.end(matches!(found, Err(Refusal::Stopped(_))));
        Ok(found?)
    }

    /// The receipt of every attempt, in the order they ran.
    #[must_use]
    pub fn receipts(&self) -> &[Receipt] {
        &self.receipts
    }

    /// The aggregate account so far. The steps of a branch that has not run
    /// are reserved.
    #[must_use]
    pub fn statement(&self) -> Statement {
        let receipts = self.receipts.iter();
        let idle = |receipt: &&Receipt| !receipt.useful;
        let balance = self.budget.balance();
        Statement {
            balance,
            replayed: receipts
                .clone()
                .map(|receipt| receipt.replayed)
                .fold(0, u64::saturating_add),
            idle: receipts.filter(idle).count(),
            peak_memory: Measure::Counted(balance.peak_memory),
            retained_state: Measure::Counted(balance.retained),
        }
    }

    fn branch(
        &self,
        continuation: Option<Continuation>,
        selection: &EpistemicEnvelope,
        steps: u64,
        cancellation: &Cancellation,
    ) -> Result<Branch, Box<Refused>> {
        let records = Records::of(selection);
        let asks = (steps, records.kept.saturating_add(records.delivered));
        match self.admit(continuation.as_ref(), selection, asks, cancellation) {
            Ok((lease, asked)) => Ok(Branch {
                investigation: self.id,
                lease,
                asked,
                selection: selection.clone(),
                continuation,
                proofs: Proofs::Kept,
            }),
            Err(denial) => Err(Box::new(Refused {
                denial,
                continuation,
            })),
        }
    }

    /// Takes a lease, pays the admission from it and checks what the
    /// attempt asks for against the investigation and then as
    /// [`Engine::admit`] does. The lease then holds `records` bytes for the
    /// copies that the caller makes, and the premises are listed. A denial
    /// states its end from the lease.
    fn admit(
        &self,
        continuation: Option<&Continuation>,
        selection: &EpistemicEnvelope,
        (steps, records): (u64, u64),
        cancellation: &Cancellation,
    ) -> Result<(Lease, Asked), Denial> {
        let own = continuation.filter(|held| {
            held.origin
                .as_ref()
                .is_some_and(|origin| origin.investigation == self.id)
        });
        let carried = own.map(Continuation::carried);
        let mut lease = self
            .budget
            .grant(steps, carried.unwrap_or_default(), cancellation)
            .map_err(Denial::Stopped)?;
        let admitted = self.admitted(continuation, selection, &mut lease);
        let admitted = admitted.and_then(|mut asked| {
            let held = lease.hold(Quantity::Memory, records);
            let listed = held.and_then(|()| premises(self.theory, selection, &mut lease));
            asked.premises = listed.map_err(Denial::Stopped)?;
            Ok(asked)
        });
        match admitted {
            Ok(asked) => Ok((lease, asked)),
            Err(denial) => {
                lease.end(matches!(denial, Denial::Stopped(_)));
                Err(denial)
            }
        }
    }

    /// Pays the admission and checks what an attempt asks for. The
    /// diagnostics of a refusal are held before they copy a name.
    fn admitted(
        &self,
        continuation: Option<&Continuation>,
        selection: &EpistemicEnvelope,
        lease: &mut Lease,
    ) -> Result<Asked, Denial> {
        lease
            .reserve(admission(&self.request, selection))
            .map_err(Denial::Stopped)?;
        let faults = self
            .outside(continuation, selection, lease)
            .map_err(Denial::Stopped)?;
        if !faults.is_empty() {
            return Err(Denial::Rejected(Rejection::new(faults)));
        }
        // Every selected scope is one of the opening request, so the scope of
        // the question is the one name that a fault can copy.
        let scope = &self.request.scope;
        if !selection.scopes.contains(scope) {
            let copied = refusal(scope).saturating_add(bytes_of::<Diagnostic<Cause>>(4));
            let held = lease.hold(Quantity::Memory, copied);
            held.map_err(Denial::Stopped)?;
        }
        let mut resource = self.request.envelopes.resource;
        resource.steps = lease.ledger().ceiling();
        let asked = (self.engine).vet(self.theory, &self.request, (resource, selection));
        asked.map(|(asked, _)| asked).map_err(Denial::Rejected)
    }

    /// One refusal for each selected scope that the investigation was not
    /// opened with, and one for a foreign continuation.
    fn outside(
        &self,
        continuation: Option<&Continuation>,
        selection: &EpistemicEnvelope,
        lease: &mut Lease,
    ) -> Result<Vec<Diagnostic<Cause>>, Stop> {
        let permitted = &self.request.envelopes.epistemic.scopes;
        let meter: &mut dyn Meter = lease;
        let mut faults = Vec::new();
        for (position, scope) in (0_u32..).zip(&selection.scopes) {
            if permitted.contains(scope) {
                continue;
            }
            meter.hold(Quantity::Memory, refusal(scope))?;
            grow(&mut faults, 1, meter)?;
            let scope = scope.clone();
            let cause = Cause::Request(RequestError::OutsideInvestigation { scope });
            let path = SourcePath::root()
                .field("envelopes")
                .field("epistemic")
                .field("scopes")
                .index(position);
            faults.push(Diagnostic::new(Kind::Refused, path, cause));
        }
        if let Some(error) = continuation.and_then(|held| self.foreign(held, selection)) {
            meter.hold(Quantity::Memory, bytes_of::<Segment>(4))?;
            grow(&mut faults, 1, meter)?;
            faults.push(invalid(SourcePath::root().field("continuation"), error));
        }
        Ok(faults)
    }

    /// Why a continuation does not belong to the investigation.
    fn foreign(&self, held: &Continuation, selection: &EpistemicEnvelope) -> Option<RequestError> {
        let query = self.theory.query(self.request.question).ok()?;
        let question = self.theory.terms().digest(query.goal).ok();
        let expected = self.theory.snapshot();
        // A scope the theory does not declare is a fault of its own.
        let mut names = selection.scopes.iter();
        let declared = names.all(|name| self.theory.scope(name).is_some());
        let accounted = held.origin.as_ref().map(|origin| origin.investigation);
        let error = if held.snapshot != expected {
            RequestError::StaleSnapshot {
                expected,
                found: held.snapshot,
            }
        } else if held.preparation != query.goal.generation() || Some(held.question) != question {
            RequestError::Continuation
        } else if accounted != Some(self.id) {
            RequestError::Unaccounted
        } else if declared
            && !held
                .state
                .continues(selection.scopes.iter().map(AsRef::as_ref))
        {
            RequestError::ChasedSelection
        } else {
            return None;
        };
        Some(error)
    }

    /// The route of an attempt from a place under a selection, and where on
    /// it the attempt starts. An attempt under the selection of its facts
    /// stays on their route.
    fn route(&mut self, place: Option<Place>, toward: &[ScopeId]) -> (usize, u64) {
        if let Some(Place { route, at }) = place
            && let Some(held) = self.routes.get(route)
            && *held.toward == *toward
        {
            return (route, at);
        }
        let mut routes = self.routes.iter();
        let known = routes.position(|route| route.from == place && *route.toward == *toward);
        let number = known.unwrap_or(self.routes.len());
        if known.is_none() {
            self.routes.push(Route {
                from: place,
                toward: toward.into(),
                reading: 0,
                kept: 0,
                explained: 0,
                applied: None,
            });
        }
        (number, 0)
    }

    /// Compares an attempt with what the investigation paid
    /// for before it, and records how far the attempt went.
    fn progress(
        &mut self,
        from: &Start,
        selection: &EpistemicEnvelope,
        evidence: &[Digest],
        ledger: &Ledger,
    ) -> Progress {
        let (place, start) = (from.place, from.at);
        let earlier = self.receipts.iter();
        let earlier = earlier.filter(|receipt| receipt.selection == *selection);
        let complete = earlier.clone().any(|receipt| receipt.spent.evidence > 0);
        let new = |identity: &Digest| {
            let mut earlier = earlier.clone();
            !earlier.any(|receipt| receipt.evidence.contains(identity))
        };
        let delivers = evidence.iter().any(new);
        let (spend, derived) = (ledger.spend(), ledger.derived());
        let applied = ledger.applied_at().map(|at| start.saturating_add(at));
        let mut progress = Progress {
            replayed: 0,
            useful: delivers,
            place: applied
                .map(|at| Place {
                    route: from.route,
                    at,
                })
                .or(place),
        };
        let Some(route) = self.routes.get_mut(from.route) else {
            return progress;
        };
        progress.useful |= applied > route.applied && !complete;
        // Both are lengths of a prefix of the steps outside reading, in
        // which maintenance and search come first.
        let reach = match from.proofs {
            Proofs::Kept => route.kept,
            Proofs::LeastHeight => route.explained,
        };
        let paid = reach.saturating_sub(start);
        let known = if complete {
            spend.maintenance.saturating_add(spend.search)
        } else {
            0
        };
        let read = if place.is_some() || complete {
            spend.reading
        } else {
            spend.reading.min(route.reading)
        };
        progress.replayed = read.saturating_add(derived.min(paid.max(known)));
        if place.is_none() {
            route.reading = route.reading.max(spend.reading);
        }
        // Attempts for either kind of evidence take the same steps until
        // the evidence begins.
        let reached = start.saturating_add(derived);
        if from.proofs == Proofs::Kept || spend.evidence == 0 {
            route.kept = route.kept.max(reached);
        }
        if from.proofs == Proofs::LeastHeight || spend.evidence == 0 {
            route.explained = route.explained.max(reached);
        }
        route.applied = route.applied.max(applied);
        progress
    }
}

/// The memory of what the investigation and the outcome keep of one attempt
/// that ran. It is held with the lease, before the selection is copied.
struct Records {
    /// The receipt and the route in the lists of the investigation.
    kept: u64,
    /// The copy of the receipt in the outcome.
    delivered: u64,
}

impl Records {
    /// A list that doubles, from four places on, takes at most four places
    /// for each entry with the space it leaves. An attempt delivers at most
    /// one piece of evidence for each side and one interpretation.
    fn of(selection: &EpistemicEnvelope) -> Self {
        let scopes = selection.scopes.len();
        let names = selection.scopes.iter();
        let text = names.fold(0, |sum: u64, name| sum.saturating_add(name.len() as u64));
        let receipt = text
            .saturating_add(map_bytes::<Box<str>>(scopes))
            .saturating_add(bytes_of::<Digest>(3));
        let places = bytes_of::<(Receipt, Route)>(4);
        let route = bytes_of::<ScopeId>(scopes);
        Self {
            kept: receipt.saturating_add(places).saturating_add(route),
            delivered: receipt,
        }
    }
}

/// The most bytes that a refusal which names a scope boxes.
fn refusal(scope: &str) -> u64 {
    bytes_of::<Segment>(8).saturating_add(scope.len() as u64)
}

/// The steps that checking a request under a selection of scopes takes.
fn admission(request: &Request, selection: &EpistemicEnvelope) -> u64 {
    let contract = request.contract.negation.len() + request.contract.closure.len();
    (selection.scopes.len() as u64)
        .saturating_add(contract as u64)
        .saturating_add(1)
}

/// The rejection of a ceiling that cannot open an investigation.
fn unfunded(stop: Stop) -> Rejection {
    let ceiling = stop.quantity().map_or("steps", Quantity::name);
    let path = SourcePath::root()
        .field("envelopes")
        .field("resource")
        .field(ceiling);
    let cause = Cause::Request(RequestError::Unfunded);
    let fault = Diagnostic::new(Kind::LimitExceeded, path, cause);
    let bound: Option<Bound> = match stop {
        Stop::BudgetExhausted(bound) => Some(bound),
        Stop::Cancelled => None,
    };
    Rejection::new(vec![match bound {
        Some(bound) => fault.with_bound(bound),
        None => fault,
    }])
}
