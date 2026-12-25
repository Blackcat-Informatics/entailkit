// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Tests of the rows, the pattern step and the signed batches.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_terms::{Term, TermId, TermStore};
use thin_rust_error::{ErrorValue, ErrorVisitor, StructuredError};

use crate::{Batch, Change, Relation, Slot, Underflow, bind, key};

/// A host's reading of an error, one event to an entry. A record directly
/// beneath the error is read for its own code and fields, and a record
/// beneath that is noted and not followed.
#[derive(Default)]
struct Reading {
    events: Vec<String>,
    depth: usize,
}

impl Reading {
    fn of(error: &dyn StructuredError) -> Vec<String> {
        let mut reading = Self::default();
        error.visit(&mut reading);
        reading.events
    }
}

impl<'error> ErrorVisitor<'error> for Reading {
    fn variant(&mut self, code: &'static str) {
        self.events.push(code.into());
    }

    fn value(&mut self, name: Option<&'static str>, value: ErrorValue<'error>) {
        let name = name.unwrap_or("entry");
        match value {
            ErrorValue::Unsigned(number) => self.events.push(format!("{name} unsigned {number}")),
            ErrorValue::Signed(number) => self.events.push(format!("{name} signed {number}")),
            ErrorValue::Record(record) if self.depth == 0 => {
                self.depth += 1;
                record.visit(self);
                self.depth -= 1;
            }
            ErrorValue::Record(_) => self.events.push(format!("{name} record")),
            _ => self.events.push(format!("{name} of another kind")),
        }
    }

    fn begin_list(&mut self, name: Option<&'static str>, length: usize) {
        let name = name.unwrap_or("entry");
        self.events.push(format!("{name} list of {length}"));
    }

    fn end_list(&mut self) {
        self.events.push("end of list".into());
    }

    fn begin_record(&mut self, name: Option<&'static str>, code: &'static str) {
        let name = name.unwrap_or("entry");
        self.events.push(format!("{name} record {code}"));
    }

    fn end_record(&mut self) {
        self.events.push("end of record".into());
    }
}

/// A store with one constant for each name, in the order of the names.
fn constants(names: &[&str]) -> (TermStore, Vec<TermId>) {
    let mut store = TermStore::new();
    let sort = store.sort("item").unwrap();
    let item = store.base(sort).unwrap();
    let terms = names
        .iter()
        .map(|name| {
            let symbol = store.symbol(name, item).unwrap();
            store.constant(symbol).unwrap()
        })
        .collect();
    (store, terms)
}

/// Adds a weight to one row of a batch.
fn weigh(batch: &mut Batch, store: &TermStore, row: &[TermId], weight: i64) {
    batch.add(key(store, row).unwrap(), row.into(), weight);
}

/// The rows of a relation with their support, in the order it reads them.
fn held(relation: &Relation<u64>) -> Vec<(Box<[TermId]>, u64)> {
    relation
        .rows()
        .map(|(_, row, support)| (row.into(), *support))
        .collect()
}

/// A relation reads its rows in the order of the content of their terms.
/// Two stores that received the same names in opposite orders issue
/// different handles and give one order of rows.
#[test]
fn a_relation_reads_rows_in_the_order_of_their_content() {
    let names = |store: &TermStore, relation: &Relation<()>| -> Vec<Vec<Box<str>>> {
        let name = |term: &TermId| {
            let Term::Const(symbol) = *store.term(*term).unwrap() else {
                panic!("a row of constants");
            };
            store.symbol_name(symbol).unwrap().into()
        };
        relation
            .rows()
            .map(|(_, row, ())| row.iter().map(name).collect())
            .collect()
    };
    let (forward, f) = constants(&["a", "b", "c"]);
    let (backward, b) = constants(&["c", "b", "a"]);
    let mut first = Relation::new();
    for row in [[f[0], f[1]], [f[1], f[2]], [f[2], f[0]]] {
        assert!(first.insert(key(&forward, &row).unwrap(), row.into(), ()));
    }
    let mut second = Relation::new();
    for row in [[b[0], b[2]], [b[1], b[0]], [b[2], b[1]]] {
        assert!(second.insert(key(&backward, &row).unwrap(), row.into(), ()));
    }
    assert_eq!(first.len(), 3);
    assert_eq!(names(&forward, &first), names(&backward, &second));
}

/// A relation holds a row once and keeps the annotation it had. A removed
/// row is gone and can enter again.
#[test]
fn a_relation_holds_a_row_once() {
    let (store, t) = constants(&["a", "b"]);
    let row = [t[0], t[1]];
    let place = key(&store, &row).unwrap();
    let mut relation = Relation::new();
    assert!(relation.is_empty());
    assert!(relation.insert(place.clone(), row.into(), 1_u8));
    assert!(!relation.insert(place.clone(), row.into(), 2_u8));
    assert_eq!(relation.get(&place), Some((&row[..], &1_u8)));
    for mark in relation.annotations_mut() {
        *mark = 7;
    }
    assert_eq!(relation.remove(&place), Some((row.into(), 7_u8)));
    assert_eq!(relation.get(&place), None);
    assert!(relation.insert(place, row.into(), 3_u8));
}

/// A pattern reads a row when its constants are the terms of the row and
/// each variable has one value. It gives a variable the value it finds.
#[test]
fn a_pattern_reads_a_row_and_binds_its_variables() {
    let (_, t) = constants(&["a", "b"]);
    let (a, b) = (t[0], t[1]);
    let mut binding = vec![None; 2];
    let pattern = [Slot::Constant(a), Slot::Variable(0), Slot::Variable(1)];
    assert!(bind(&pattern, &[a, b, a], &mut binding));
    assert_eq!(binding, [Some(b), Some(a)]);
    // A bound variable reads only its value.
    assert!(bind(&[Slot::Variable(0)], &[b], &mut binding));
    assert!(!bind(&[Slot::Variable(0)], &[a], &mut binding));
    // One variable at two positions reads one term at both.
    let twice = [Slot::Variable(0), Slot::Variable(0)];
    assert!(bind(&twice, &[a, a], &mut [None]));
    assert!(!bind(&twice, &[a, b], &mut [None]));
    // Another constant, another length and a variable beyond the binding
    // read nothing.
    assert!(!bind(&[Slot::Constant(a)], &[b], &mut []));
    assert!(!bind(&[Slot::Constant(a)], &[a, a], &mut []));
    assert!(!bind(&[Slot::Variable(1)], &[a], &mut [None]));
}

/// The weights of one row add up in a batch, and a row whose weights add
/// up to zero leaves it.
#[test]
fn the_weights_of_a_batch_add_up_and_cancel() {
    let (store, t) = constants(&["a", "b"]);
    let (stays, leaves) = ([t[0], t[1]], [t[1], t[0]]);
    let mut batch = Batch::new();
    weigh(&mut batch, &store, &stays, 1);
    weigh(&mut batch, &store, &leaves, 1);
    weigh(&mut batch, &store, &stays, 2);
    weigh(&mut batch, &store, &leaves, -1);
    weigh(&mut batch, &store, &leaves, 0);
    assert_eq!(batch.len(), 1);
    let changes: Vec<_> = batch
        .changes()
        .map(|(_, row, weight)| (row, weight))
        .collect();
    assert_eq!(changes, [(&stays[..], 3)]);
    weigh(&mut batch, &store, &stays, -3);
    assert!(batch.is_empty());
}

/// A batch moves the support of rows. A row appears when its support
/// leaves zero and vanishes when it returns to zero, and a row that keeps
/// some support does neither.
#[test]
fn a_batch_moves_support_and_names_what_appeared_and_vanished() {
    let (store, t) = constants(&["a", "b"]);
    let (once, twice) = ([t[0], t[1]], [t[1], t[0]]);
    let mut relation = Relation::new();
    let mut seed = Batch::new();
    weigh(&mut seed, &store, &once, 1);
    weigh(&mut seed, &store, &twice, 2);
    let appeared = relation.apply(&seed).unwrap();
    assert_eq!(appeared.appeared.len(), 2);
    assert_eq!(appeared.vanished.len(), 0);

    let mut withdrawal = Batch::new();
    weigh(&mut withdrawal, &store, &once, -1);
    weigh(&mut withdrawal, &store, &twice, -1);
    let change = relation.apply(&withdrawal).unwrap();
    let gone = key(&store, &once).unwrap();
    assert_eq!(
        change,
        Change {
            appeared: vec![],
            vanished: vec![gone]
        }
    );
    assert_eq!(held(&relation), [(twice.into(), 1)]);
}

/// A batch that withdraws a row more often than it is held is refused and
/// changes nothing, the rows it could have changed included. A host reads
/// the refusal as the terms of the row in order, the support and the
/// weight.
#[test]
fn a_withdrawal_beyond_the_support_changes_nothing() {
    let (store, t) = constants(&["a", "b"]);
    let (held_once, absent) = ([t[0], t[0]], [t[1], t[1]]);
    let mut relation = Relation::new();
    let mut seed = Batch::new();
    weigh(&mut seed, &store, &held_once, 1);
    relation.apply(&seed).unwrap();
    let before = relation.clone();

    let mut batch = Batch::new();
    weigh(&mut batch, &store, &held_once, 4);
    weigh(&mut batch, &store, &absent, -1);
    let refused = relation.apply(&batch);
    let underflow = Underflow {
        row: absent.into(),
        held: 0,
        weight: -1,
    };
    assert_eq!(refused, Err(underflow));
    assert_eq!(relation, before);
    let term = format!("index unsigned {}", t[1].index());
    let reading = [
        "underflow",
        "row list of 2",
        "handle",
        term.as_str(),
        "generation record",
        "handle",
        term.as_str(),
        "generation record",
        "end of list",
        "held unsigned 0",
        "weight signed -1",
    ];
    assert_eq!(Reading::of(refused.as_ref().unwrap_err()), reading);

    let mut twice = Batch::new();
    weigh(&mut twice, &store, &held_once, -2);
    assert!(relation.apply(&twice).is_err());
    assert_eq!(relation, before);
}
