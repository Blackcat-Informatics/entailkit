// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Direct calls of the instance under a chase: what it reserves before it
//! takes memory, and the rows it refuses.

use alloc::boxed::Box;
use alloc::vec::Vec;

use entailkit_chase::{State, certify, chase};
use entailkit_datalog::{Halt, Instance, Passes, Pattern};
use entailkit_evidence::Meter;
use entailkit_session::Ledger;

use super::{ledger, stated};
use crate::{Amounts, Cancellation, Charge, Mismatch, Quantity, Refusals, Stop};

fn held(steps: u64) -> Ledger {
    let mut ledger = Ledger::new(steps, Amounts::UNBOUNDED, &Cancellation::new());
    ledger.attribute(Charge::Search);
    ledger
}

/// INVARIANT: the reading of an atom and the one way an empty body holds
/// reserve the number of variables before they take a buffer of that size.
/// An instance that took the buffer first would take memory in the width of
/// a rule that no ceiling sees.
#[test]
fn a_buffer_as_wide_as_a_rule_is_reserved_before_it_is_taken() {
    let (theory, _) = stated(&["p x > r x y"], &["p a"], &[]);
    let mut passes = Passes::default();
    let mut meter = ledger();
    let mut instance = Instance::open(&theory, &[], &mut passes, &mut meter).unwrap();
    let atom = &theory.rules()[0].body[0];
    let width = 1 << 10;

    let refused = instance.pattern(atom, width, &mut held(width as u64 - 1));
    assert!(matches!(refused, Err(Halt::Stopped(_))));
    // An invalid width fails after the reader has taken the account.
    // Its temporary slots leave with it, and the instance still owns
    // every byte that it held on entry.
    let before = meter.levels().held();
    assert!(instance.pattern(atom, 0, &mut meter).is_err());
    assert_eq!(meter.levels().held(), before);
    assert!(instance.pattern(atom, width, &mut meter).is_ok());

    let refused = instance.matches(&[], width, &mut held(width as u64));
    assert!(matches!(refused, Err(Halt::Stopped(_))));
    let found = instance.matches(&[], width, &mut held(width as u64 + 1));
    let ways = found.unwrap();
    assert_eq!((ways.len(), ways[0].len()), (1, 1));
    instance.end(&mut meter);
    assert_eq!(
        meter.levels().held().of(Quantity::Memory),
        entailkit_session::CONTROL + passes.memory()
    );
}

/// A meter that refuses nothing and keeps the size of each reservation.
#[derive(Default)]
struct Log(Vec<u64>);

impl Meter for Log {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        self.0.push(steps);
        Ok(())
    }

    fn hold(&mut self, _: Quantity, _: u64) -> Result<(), Stop> {
        Ok(())
    }

    fn release(&mut self, _: Quantity, _: u64) {}
}

/// INVARIANT: a chase reserves the width of a rule for each buffer of that
/// width: one for the variables it marks as it opens, one for each atom it
/// reads, one for the ways the body holds, and one for the test of its
/// triggers. The rule has six variables. The two unary joins each add six
/// entries for a search with no prefix and seven for the six variables and
/// one annotation of the result. The trigger is satisfied, so no way the
/// body holds is read and its readers reserve nothing.
#[test]
fn a_chase_reserves_the_width_of_a_rule_for_each_buffer() {
    let rule = "p x > s x u v w y z z z z";
    let (theory, asks) = stated(&[rule], &["p a", "s a a a a a a a a a"], &["p a"]);
    assert_eq!(theory.rules()[0].variables.len(), 6);
    let survey = [theory.scope("survey").unwrap()];
    let certificate = certify(&theory, &survey, &mut Refusals::default(), &mut ledger()).unwrap();
    let question = theory.query(asks[0]).unwrap();
    let (mut state, mut log) = (State::default(), Log::default());
    chase(
        &theory,
        Some(question),
        &survey,
        &certificate,
        &mut state,
        &mut log,
    )
    .unwrap();
    let reserved = |steps: u64| log.0.iter().filter(|&&size| size == steps).count();
    assert_eq!((reserved(6), reserved(7)), (7, 2));
}

/// INVARIANT: a row given to an instance has the operands of its relation,
/// also when the relation holds no row yet. A refused row adds nothing, and
/// a row given twice adds one fact. An instance that took the number of
/// operands from the row would store a row that its relation cannot have.
#[test]
fn a_row_with_other_operands_than_its_relation_is_refused() {
    let (theory, _) = stated(&["p x > q x"], &["r a b"], &[]);
    let mut passes = Passes::default();
    let survey = [theory.scope("survey").unwrap()];
    let mut instance = Instance::open(&theory, &survey, &mut passes, &mut ledger()).unwrap();
    instance.close(&mut ledger()).unwrap();
    let pattern = instance.pattern(&theory.rules()[0].body[0], 1, &mut ledger());
    let unary = pattern.unwrap();
    let claimed = instance.pattern(&theory.claims()[0].content, 0, &mut ledger());
    let pair: Box<[u32]> = claimed.unwrap().row().unwrap();
    assert_eq!(pair.len(), 2);

    let (left, right) = (pair[0], pair[1]);
    let row = |ids: &[u32]| -> Box<[u32]> { ids.into() };
    let mut refuses = |rows: &[(&Pattern, Box<[u32]>)]| {
        let halt = instance.add(&[], rows, &mut ledger()).unwrap_err();
        assert_eq!(halt, Halt::Failed(Mismatch::Length));
        assert_eq!(instance.grounds(&mut ledger()).unwrap().len(), 1);
    };
    refuses(&[(&unary, row(&[]))]);
    refuses(&[(&unary, row(&[left, right]))]);
    refuses(&[(&unary, row(&[left])), (&unary, row(&[left, right]))]);

    let rows = [
        (&unary, row(&[left])),
        (&unary, row(&[right])),
        (&unary, row(&[left])),
    ];
    instance.add(&[], &rows, &mut ledger()).unwrap();
    assert_eq!(instance.grounds(&mut ledger()).unwrap().len(), 3);
}
