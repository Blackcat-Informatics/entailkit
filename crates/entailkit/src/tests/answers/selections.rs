// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The memory of attempts on a chased theory that select many scopes, or a
//! scope with a long name.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use entailkit_core::bytes_of;
use entailkit_evidence::Meter;
use entailkit_ir::ScopeId;
use entailkit_kernel::{Refusal, check};
use entailkit_session::CONTROL;

use super::chase::Text;
use super::{asked, prepared_by};
use crate::engine::inputs;
use crate::{
    Balance, Cancellation, Denial, Engine, EpistemicEnvelope, Evaluation, HostGrant, Investigation,
    PreparedTheory, Quantity, Refused, Request, ResourceEnvelope, ScopeGrant, Stop, Unverified,
};

const STEPS: u64 = 1 << 20;

/// A chased theory with some scopes besides the survey, the engine that
/// admits it and a request that selects every scope.
struct Wide {
    engine: Engine,
    theory: PreparedTheory,
    request: Request,
}

impl Wide {
    fn new(names: &[String]) -> Self {
        let mut text = Text::new();
        text.rule("c x > s x y, d y");
        text.rule("s x y > e y");
        text.fact("c a");
        let query = text.query("e a");
        for name in names {
            text.order.draft.scope(name).unwrap();
        }
        let resource = ResourceEnvelope {
            source_units: 1 << 20,
            steps: STEPS,
            ..ResourceEnvelope::UNBOUNDED
        };
        let engine = Engine::new(HostGrant {
            resource,
            scopes: ScopeGrant::Any,
        });
        let theory = prepared_by(&engine, &text.order);
        let names = names.iter().map(String::as_str);
        let names: Vec<&str> = ["survey"].into_iter().chain(names).collect();
        let mut request = asked(query, &names, STEPS);
        request.envelopes.resource = resource;
        Self {
            engine,
            theory,
            request,
        }
    }

    fn numbered(count: usize) -> Self {
        let names: Vec<String> = (0..count).map(|number| format!("n{number}")).collect();
        Self::new(&names)
    }

    /// Every scope that the request selects.
    fn all(&self) -> &EpistemicEnvelope {
        &self.request.envelopes.epistemic
    }

    /// The bytes of the list of the selected scopes.
    fn listed(&self) -> u64 {
        bytes_of::<ScopeId>(self.all().scopes.len())
    }

    fn limited(&self, memory: u64) -> Request {
        let mut request = self.request.clone();
        request.envelopes.resource.memory = memory;
        request
    }

    fn open(&self, memory: u64) -> Investigation<'_> {
        Investigation::open(&self.engine, &self.theory, self.limited(memory)).unwrap()
    }
}

/// INVARIANT: a chase stopped before opening binds the selected names.
/// A change in declaration order changes local handles only.
#[test]
fn a_partial_chase_identifies_scopes_across_preparations() {
    let cancelled = Cancellation::new();
    cancelled.cancel();
    let identity = |names: [&str; 2], exclude: &str| {
        let mut wide = Wide::new(&names.map(String::from));
        wide.request
            .envelopes
            .epistemic
            .scopes
            .retain(|name| &**name != exclude);
        let report = wide
            .engine
            .investigate(&wide.theory, &wide.request, &cancelled);
        assert_eq!(report.evaluation, Evaluation::Stopped(Stop::Cancelled));
        report.partial().unwrap().identity
    };
    let a = identity(["a", "b"], "b");
    assert_eq!(a, identity(["b", "a"], "b"));
    assert_ne!(a, identity(["b", "a"], "a"));
}

/// The balance of an investigation. What is retained is a part of the memory
/// held, and that is within its peak.
fn balance(investigation: &Investigation<'_>) -> Balance {
    let balance = investigation.statement().balance;
    assert!(CONTROL + balance.retained <= balance.memory);
    assert!(balance.memory <= balance.peak_memory);
    balance
}

/// Whether an attempt or a lease ended at the ceiling on memory.
fn short(stop: Stop) -> bool {
    stop.quantity() == Some(Quantity::Memory)
}

fn denied(refused: &Refused) -> bool {
    matches!(refused.denial, Denial::Stopped(stop) if short(stop))
}

/// Begins an attempt over every scope, cancels it, runs it and drops what it
/// returns.
fn cancelled(wide: &Wide, investigation: &mut Investigation<'_>) {
    let cancellation = Cancellation::new();
    let branch = investigation.begin(wide.all(), 1 << 16, &cancellation);
    cancellation.cancel();
    let outcome = investigation.run(branch.unwrap()).unwrap();
    let stopped = Evaluation::Stopped(Stop::Cancelled);
    assert_eq!(outcome.report.evaluation, stopped);
    assert_eq!(outcome.report.continuation.as_ref().unwrap().memory(), 0);
    balance(investigation);
}

/// INVARIANT: an attempt that is cancelled before it opens its chase leaves
/// its record on the account and nothing else, however many scopes it
/// selects. After each of three such attempts the memory held is the control
/// space and one record more. The next attempt then ends at the peak it
/// states and stops one byte below. An account that gave back bytes no lease
/// held would let the attempt end below that peak.
#[test]
fn a_cancelled_attempt_over_many_scopes_leaves_only_its_record() {
    let wide = Wide::numbered(300);
    let after = |memory: u64| {
        let mut investigation = wide.open(memory);
        let mut kept = Vec::new();
        for _ in 0..3 {
            cancelled(&wide, &mut investigation);
            let balance = balance(&investigation);
            assert_eq!(balance.memory, CONTROL + balance.retained);
            kept.push(balance.retained);
        }
        assert!(kept[0] > wide.listed());
        assert_eq!(kept, [kept[0], 2 * kept[0], 3 * kept[0]]);
        let never = Cancellation::new();
        let branch = investigation.begin(wide.all(), 1 << 16, &never).unwrap();
        let outcome = investigation.run(branch).unwrap();
        let peak = balance(&investigation).peak_memory;
        assert!(peak <= memory);
        (outcome.report.evaluation, peak)
    };
    let (whole, peak) = after(u64::MAX);
    assert_eq!(whole, Evaluation::Completed);
    assert_eq!(after(peak), (Evaluation::Completed, peak));
    let (stopped, _) = after(peak - 1);
    assert!(matches!(stopped, Evaluation::Stopped(stop) if short(stop)));
}

/// BOUNDARY: a selection whose copies take more than the control space is
/// counted exactly. A cancelled attempt gives back what it held and no more.
/// An investigation whose ceiling has no room for the copies refuses the
/// attempt on memory, and nothing stays held. A list of the scopes that no
/// account held would make the memory retained greater than the memory held.
#[test]
fn a_selection_larger_than_the_control_space_is_counted_exactly() {
    let wide = Wide::numbered(1500);
    assert!(wide.listed() > CONTROL);
    let mut investigation = wide.open(u64::MAX);
    cancelled(&wide, &mut investigation);
    let left = balance(&investigation);
    assert_eq!(left.memory, CONTROL + left.retained);

    let investigation = wide.open(2 * CONTROL);
    let refused = investigation.begin(wide.all(), 1 << 16, &Cancellation::new());
    assert!(denied(&refused.unwrap_err()));
    let left = balance(&investigation);
    assert_eq!((left.memory, left.retained), (CONTROL, 0));
}

/// BOUNDARY: a direct attempt and a check hold the list of the selected
/// scopes before they make it. One byte below, each stops on memory and
/// names the control space with the list, and the attempt states a peak of
/// the control space and a continuation of no memory.
#[test]
fn the_list_of_the_selected_scopes_is_held_before_it_is_made() {
    let wide = Wide::numbered(1500);
    let never = Cancellation::new();
    let whole = wide.engine.investigate(&wide.theory, &wide.request, &never);
    let needed = CONTROL + wide.listed();
    let request = wide.limited(needed - 1);
    let reached = |stop: Stop| match stop {
        Stop::BudgetExhausted(bound) if short(stop) => bound.observed,
        stop => panic!("expected a stop on memory, found {stop}"),
    };
    let stopped = wide.engine.investigate(&wide.theory, &request, &never);
    let Evaluation::Stopped(stop) = stopped.evaluation else {
        panic!("the list is held");
    };
    assert_eq!(reached(stop), needed);
    let peak = stopped.attempt.unwrap().peak.of(Quantity::Memory);
    assert_eq!(peak, CONTROL);
    assert_eq!(stopped.continuation.unwrap().memory(), 0);
    let checked = wide
        .engine
        .verify(&wide.theory, &request, whole.closure.as_ref().unwrap());
    let Err(Unverified::Stopped(stop)) = checked else {
        panic!("the list is held");
    };
    assert_eq!(reached(stop), needed);
}

/// INVARIANT: a branch holds its copies from the moment it exists, and gives
/// back exactly those when it is dropped before it runs. Two branches
/// together stay within one ceiling: one byte below what both hold, the
/// second is refused on memory, and it begins once the first is dropped.
/// Branches that made their copies before a hold would both begin.
#[test]
fn two_branches_hold_their_copies_under_one_ceiling() {
    let wide = Wide::numbered(300);
    let never = Cancellation::new();
    let begin =
        |investigation: &Investigation<'_>| investigation.begin(wide.all(), 1 << 16, &never);
    let investigation = wide.open(u64::MAX);
    let branch = begin(&investigation).unwrap();
    let one = balance(&investigation).memory - CONTROL;
    assert!(one > CONTROL + wide.listed());
    drop(branch);
    assert_eq!(balance(&investigation).memory, CONTROL);

    let both = CONTROL + 2 * one;
    let investigation = wide.open(both);
    let branches = [begin(&investigation), begin(&investigation)].map(Result::unwrap);
    assert_eq!(balance(&investigation).memory, both);
    drop(branches);
    let investigation = wide.open(both - 1);
    let first = begin(&investigation).unwrap();
    assert!(denied(&begin(&investigation).unwrap_err()));
    assert_eq!(balance(&investigation).memory, CONTROL + one);
    drop(first);
    begin(&investigation).unwrap();
}

/// BOUNDARY: one selected scope whose name is longer than the memory left
/// for an attempt is refused on memory, whether the investigation was opened
/// with the scope or not. With room for the name, a scope outside the
/// investigation is rejected with its path.
#[test]
fn a_scope_name_longer_than_the_grant_is_refused_on_memory() {
    let long = "n".repeat(9000);
    let wide = Wide::new(&[long]);
    let never = Cancellation::new();
    let investigation = wide.open(2 * CONTROL);
    let refused = investigation.begin(wide.all(), 1 << 16, &never);
    assert!(denied(&refused.unwrap_err()));
    let mut narrow = wide.limited(2 * CONTROL);
    narrow
        .envelopes
        .epistemic
        .scopes
        .retain(|name| &**name == "survey");
    for (memory, refused) in [(2 * CONTROL, true), (u64::MAX, false)] {
        narrow.envelopes.resource.memory = memory;
        let investigation =
            Investigation::open(&wide.engine, &wide.theory, narrow.clone()).unwrap();
        let outside = investigation.begin(wide.all(), 1 << 16, &never);
        assert_eq!(denied(&outside.unwrap_err()), refused);
        assert_eq!(balance(&investigation).memory, CONTROL);
    }
}

/// A meter that refuses one request for memory by its number, and keeps the
/// level and every request.
#[derive(Default)]
pub(super) struct Refusing {
    pub(super) refused: Option<usize>,
    pub(super) requests: Vec<u64>,
    pub(super) held: u64,
}

impl Meter for Refusing {
    fn reserve(&mut self, _: u64) -> Result<(), Stop> {
        Ok(())
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop> {
        if quantity == Quantity::Memory {
            self.requests.push(amount);
            if self.refused == Some(self.requests.len()) {
                return Err(Stop::Cancelled);
            }
            self.held += amount;
        }
        Ok(())
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        if quantity == Quantity::Memory {
            self.held -= amount;
        }
    }
}

/// INVARIANT: the last memory that a check asks for is its copy of the
/// selected scopes. It is what the judgment keeps held, and a check that is
/// refused it stops and holds nothing. The tables of the check take more
/// than the copy and are given back before it, so no ceiling on memory alone
/// shows a copy that was made without a hold.
#[test]
fn a_judgment_holds_its_copy_of_the_selected_scopes() {
    let wide = Wide::numbered(1500);
    let never = Cancellation::new();
    let whole = (wide.engine).investigate(&wide.theory, &wide.request, &never);
    let proof = whole.closure.unwrap();
    let asked = wide
        .engine
        .admit(&wide.theory, &wide.request)
        .unwrap()
        .asked;
    let mut meter = Refusing::default();
    let judgment = check(&inputs(&wide.theory, &asked), &proof, &mut meter).unwrap();
    assert_eq!(judgment.memory(), wide.listed());
    let last = meter.requests.last().copied();
    assert_eq!((last, meter.held), (Some(wide.listed()), wide.listed()));
    let mut meter = Refusing {
        refused: Some(meter.requests.len()),
        ..Refusing::default()
    };
    let refused = check(&inputs(&wide.theory, &asked), &proof, &mut meter);
    assert_eq!(refused, Err(Refusal::Stopped(Stop::Cancelled)));
    let last = meter.requests.last().copied();
    assert_eq!((last, meter.held), (Some(wide.listed()), 0));
}
