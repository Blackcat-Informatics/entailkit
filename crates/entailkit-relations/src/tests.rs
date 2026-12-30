// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Tests of the runs, the step of a join, the rows of terms and the signed
//! batches.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::convert::Infallible;

use entailkit_core::{Account, Quantity, bytes_of};
use entailkit_terms::{Term, TermId, TermStore};
use thin_rust_error::{ErrorValue, ErrorVisitor, StructuredError};

use crate::{
    Batch, Change, Probe, Records, Relation, Run, Seek, Slot, Solutions, Tiers, Underflow, key,
    lines, merged,
};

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
    assert_eq!(relation.remove(&place), Some((row.into(), 1_u8)));
    assert_eq!(relation.get(&place), None);
    assert!(relation.insert(place, row.into(), 3_u8));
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
    assert_eq!(
        batch.get(&key(&store, &stays).unwrap()),
        Some((&stays[..], 3))
    );
    assert_eq!(batch.get(&key(&store, &leaves).unwrap()), None);
    weigh(&mut batch, &store, &stays, -3);
    assert!(batch.is_empty());
    assert_eq!(batch.memory(), 0);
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
    let appeared = relation.change(&seed).unwrap();
    assert_eq!(appeared.appeared.len(), 2);
    assert_eq!(appeared.vanished.len(), 0);
    relation.apply(&seed).unwrap();

    let mut withdrawal = Batch::new();
    weigh(&mut withdrawal, &store, &once, -1);
    weigh(&mut withdrawal, &store, &twice, -1);
    // What a batch would change is read without moving any support.
    let before = relation.clone();
    let change = relation.change(&withdrawal).unwrap();
    assert_eq!(relation, before);
    relation.apply(&withdrawal).unwrap();
    let gone = key(&store, &once).unwrap();
    assert_eq!(
        change,
        Change {
            appeared: vec![],
            vanished: vec![gone]
        }
    );
    assert_eq!(held(&relation), [(twice.into(), 1)]);
    assert!(relation.memory() > 0);
    let mut last = Batch::new();
    weigh(&mut last, &store, &twice, -1);
    relation.apply(&last).unwrap();
    assert_eq!((relation.len(), relation.memory()), (0, 0));
}

/// A batch that withdraws a row more often than it is held is refused and
/// changes nothing, the rows it could have changed included. A host reads
/// the refusal as the terms of the row in order, the support and the
/// weight.
#[test]
fn a_withdrawal_beyond_the_support_changes_nothing() {
    let (store, t) = constants(&["a", "b"]);
    let (held_once, absent) = ([t[0], t[0]], [t[1], t[0]]);
    let mut relation = Relation::new();
    let mut seed = Batch::new();
    weigh(&mut seed, &store, &held_once, 1);
    relation.apply(&seed).unwrap();
    let before = relation.clone();

    let mut batch = Batch::new();
    weigh(&mut batch, &store, &held_once, 4);
    weigh(&mut batch, &store, &absent, -1);
    let underflow = Underflow {
        row: absent.into(),
        held: 0,
        weight: -1,
    };
    assert_eq!(relation.change(&batch), Err(underflow.clone()));
    let refused = relation.apply(&batch);
    assert_eq!(refused, Err(underflow));
    assert_eq!(relation, before);
    let terms = absent.map(|term| format!("index unsigned {}", term.index()));
    let reading = [
        "underflow",
        "row list of 2",
        "handle",
        terms[0].as_str(),
        "generation record",
        "handle",
        terms[1].as_str(),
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

/// An account that counts and never refuses.
struct Counting<'a> {
    steps: &'a mut u64,
    joins: &'a mut u64,
}

impl Account for Counting<'_> {
    type Stop = Infallible;

    fn spend(&mut self, steps: u64) -> Result<(), Infallible> {
        *self.steps += steps;
        Ok(())
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Infallible> {
        if quantity == Quantity::Joins {
            *self.joins += amount;
        }
        Ok(())
    }

    fn release(&mut self, _: Quantity, _: u64) {}
}

/// An account whose counts nobody reads.
struct Free;

impl Account for Free {
    type Stop = Infallible;

    fn spend(&mut self, _: u64) -> Result<(), Infallible> {
        Ok(())
    }

    fn hold(&mut self, _: Quantity, _: u64) -> Result<(), Infallible> {
        Ok(())
    }

    fn release(&mut self, _: Quantity, _: u64) {}
}

/// The run of some rows, annotated from `first` on in the order of the
/// rows.
fn run_of(arity: usize, rows: &[&[u32]], first: u64) -> Run {
    let mut records = Records::new(arity);
    for row in rows {
        records.push(row, &mut Free).unwrap();
    }
    let sorted = records.sort(&mut Free).unwrap();
    let mut pick = |group: &[u64], _: &mut _| Ok::<_, Infallible>(group[0]);
    sorted.run(&[], first, &mut pick, &mut Free).unwrap().0
}

/// The rows of a run in order, each with its annotation.
fn rows_of(run: &Run) -> Vec<(Vec<u32>, u64)> {
    let mut rows = Vec::new();
    let mut visit = |row: &[u32], note: u64, _: &mut _| {
        rows.push((row.to_vec(), note));
        Ok::<_, Infallible>(())
    };
    run.each(&mut visit, &mut Free).unwrap();
    rows
}

/// The run of the 4097 rows `[7, at]` and the number its annotations begin
/// at. Each column has a block of 4096 values and a block of one value, and
/// the last row alone has an annotation above 32 bits.
fn two_blocks() -> (Run, u64) {
    let first: u64 = (1 << 32) - 4096;
    let rows: Vec<[u32; 2]> = (0..4097).map(|at| [7, at]).collect();
    let borrowed: Vec<&[u32]> = rows.iter().map(|row| &row[..]).collect();
    (run_of(2, &borrowed, first), first)
}

/// A run stores each block of a column at the narrowest width that holds
/// its greatest value, and an annotation above 32 bits widens only its own
/// block. A pass over the run spends the lines of the stored values.
#[test]
fn a_run_stores_each_block_at_the_narrowest_width() {
    let (run, first) = two_blocks();
    assert_eq!((run.arity(), run.rows()), (2, 4097));
    // Each column has a block of 4096 values and a block of one value, and
    // a block takes eight bytes besides its values.
    let ones = (8 + 4096) + (8 + 1);
    let twos = (8 + 4096 * 2) + (8 + 2);
    let notes = (8 + 4096 * 4) + (8 + 8);
    assert_eq!(run.bytes(), ones + twos + notes);
    let expected: Vec<_> = (0..4097_u32)
        .map(|at| (vec![7, at], first + u64::from(at)))
        .collect();
    assert_eq!(rows_of(&run), expected);
    let mut steps = 0;
    let mut visit = |_: &[u32], _: u64, _: &mut _| Ok::<_, Infallible>(());
    run.each(
        &mut visit,
        &mut Counting {
            steps: &mut steps,
            joins: &mut 0,
        },
    )
    .unwrap();
    assert_eq!(steps, (64 + 1) + (128 + 1) + (256 + 1));
}

/// A search and the step of a join read the rows on both sides of the end
/// of a block as they read any others. Row 4096 is the first of the second
/// block of every column, and its annotation is the only one above 32
/// bits. The step reads it where it copies the rows of a key and where it
/// compares rows one by one, and a pass that crosses the end of a block
/// spends the lines of both blocks.
#[test]
fn a_search_and_a_join_step_read_across_the_end_of_a_block() {
    let (run, first) = two_blocks();
    let mut seek = Seek::new(&run);
    let sought = [
        ([7, 4095], (4095, 4096)),
        ([7, 4096], (4096, 4097)),
        ([7, 4097], (4097, 4097)),
    ];
    for (key, found) in sought {
        assert_eq!(seek.range(&key, &mut Free).unwrap(), found, "{key:?}");
    }
    assert_eq!(seek.note(4095, &mut Free).unwrap(), Some((1 << 32) - 1));
    assert_eq!(seek.note(4096, &mut Free).unwrap(), Some(1 << 32));

    let (x, y, seven) = (Slot::Variable(0), Slot::Variable(1), Slot::Constant(7));
    let mut search = 0;
    Seek::new(&run)
        .range(
            &[7],
            &mut Counting {
                steps: &mut search,
                joins: &mut 0,
            },
        )
        .unwrap();
    let (mut steps, mut joins) = (0, 0);
    let all = Solutions::start(3, &mut Free)
        .unwrap()
        .extend(
            &[seven, y],
            &[&run],
            &mut Counting {
                steps: &mut steps,
                joins: &mut joins,
            },
        )
        .unwrap();
    let expected: Vec<_> = (0..4097_u32)
        .map(|at| (vec![None, Some(at), None], vec![first + u64::from(at)]))
        .collect();
    assert_eq!(solved(&all, 1), expected);
    // Six entries for setup, eleven for the keyed search and four for
    // the solution columns. Traffic also includes two lines for the row
    // bounds, the second column, annotations and the two output columns.
    let buffers = 6 + 11 + 4;
    let written = lines(4 * 4097) + lines(8 * 4097);
    assert_eq!(
        steps - search,
        buffers + 2 + (128 + 1) + (256 + 1) + written
    );
    assert_eq!(joins, 4097, "one for each row found");

    // One row is found, and each row is tested to find it.
    for at in [4095_u32, 4096] {
        let (mut steps, mut joins) = (0, 0);
        let last = Solutions::start(3, &mut Free)
            .unwrap()
            .extend(
                &[x, Slot::Constant(at)],
                &[&run],
                &mut Counting {
                    steps: &mut steps,
                    joins: &mut joins,
                },
            )
            .unwrap();
        let note = first + u64::from(at);
        assert_eq!(solved(&last, 1), [(vec![Some(7), None, None], vec![note])]);
        assert_eq!(joins, 4097);
    }
}

/// A seek returns the rows that begin with a key, whatever it sought
/// before. Keys that ascend, keys that descend and keys that share a prefix
/// each start from the search before them, and a key that no row begins
/// with reads as the place such rows would take.
#[test]
fn a_seek_finds_the_rows_that_begin_with_a_key() {
    let rows: Vec<[u32; 3]> = (0..64)
        .map(|at| [at / 16, at / 4 % 4, at % 4])
        .filter(|[a, b, c]| (a * 7 + b * 3 + c) % 5 > 1)
        .collect();
    let borrowed: Vec<&[u32]> = rows.iter().map(|row| &row[..]).collect();
    let run = run_of(3, &borrowed, 50);
    let mut keys: Vec<Vec<u32>> = vec![vec![]];
    for a in 0..5 {
        keys.push(vec![a]);
        for b in 0..5 {
            keys.push(vec![a, b]);
            keys.extend((0..5).map(|c| vec![a, b, c]));
        }
    }
    // A stride of 59 visits each of the 156 keys once and moves both ways.
    let mut seek = Seek::new(&run);
    for at in 0..keys.len() {
        let key = &keys[at * 59 % keys.len()];
        let below = rows.iter().filter(|row| row[..key.len()] < key[..]);
        let equal = rows.iter().filter(|row| row[..key.len()] == key[..]);
        let (below, equal) = (below.count() as u64, equal.count() as u64);
        let found = seek.range(key, &mut Free).unwrap();
        assert_eq!(found, (below, below + equal), "{key:?}");
    }
    assert_eq!(seek.range(&[0, 0, 2, 0], &mut Free).unwrap(), (0, 0));
    assert_eq!(seek.note(1, &mut Free).unwrap(), Some(51));
    assert_eq!(seek.note(run.rows(), &mut Free).unwrap(), None);
}

/// A probe spends a step only when it brings in a line the search did not
/// probe last. Every search of a column that fits one line therefore costs
/// one step in all, and so does every read of its annotations. A refused
/// line is not a line brought in: a search and a read of an annotation that
/// are refused it owe it again until it is paid.
#[test]
fn a_probe_spends_a_step_only_for_a_new_line() {
    let rows: Vec<[u32; 1]> = (0..64).map(|at| [at]).collect();
    let borrowed: Vec<&[u32]> = rows.iter().map(|row| &row[..]).collect();
    let run = run_of(1, &borrowed, 0);
    let mut seek = Seek::new(&run);
    let mut steps = 0;
    for id in [40, 3, 63, 17] {
        let found = seek
            .range(
                &[id],
                &mut Counting {
                    steps: &mut steps,
                    joins: &mut 0,
                },
            )
            .unwrap();
        assert_eq!(found, (u64::from(id), u64::from(id) + 1));
        let note = seek
            .note(
                found.0,
                &mut Counting {
                    steps: &mut steps,
                    joins: &mut 0,
                },
            )
            .unwrap();
        assert_eq!(note, Some(u64::from(id)));
    }
    assert_eq!(steps, 2);

    let mut seek = Seek::new(&run);
    let mut account = Stepped {
        left: 0,
        counted: Counting {
            steps: &mut 0,
            joins: &mut 0,
        },
    };
    for (left, found) in [(0, Err(())), (0, Err(())), (1, Ok((40, 41)))] {
        account.left = left;
        assert_eq!(seek.range(&[40], &mut account), found);
    }
    assert_eq!(seek.range(&[17], &mut account), Ok((17, 18)));
    for (left, note) in [(0, Err(())), (0, Err(())), (1, Ok(Some(40)))] {
        account.left = left;
        assert_eq!(seek.note(40, &mut account), note);
    }
    assert_eq!(seek.note(17, &mut account), Ok(Some(17)));
}

/// Tiers hold every pushed row, keep the last push apart as the newest run
/// and merge settled runs until each has more than twice the rows of the
/// next. A settled run of three rows stays apart from a run of one row and
/// merges with two, which defeats tiers that merge every run at each push.
#[test]
fn tiers_merge_settled_runs_that_are_close_in_size() {
    let mut tiers = Tiers::default();
    let mut shapes = Vec::new();
    for at in 0..6_u32 {
        let run = run_of(1, &[&[at * 5 % 6]], u64::from(at));
        let push = tiers.push(run.clone(), &mut Free).unwrap();
        tiers.install(push, &mut Free);
        assert_eq!(tiers.newest(), &run);
        let settled = tiers.settled();
        assert!(
            settled
                .windows(2)
                .all(|pair| pair[0].rows() > 2 * pair[1].rows())
        );
        assert_eq!(tiers.rows(), u64::from(at) + 1);
        shapes.push(settled.iter().map(Run::rows).collect::<Vec<_>>());
    }
    let expected = [vec![], vec![1], vec![2], vec![3], vec![3, 1], vec![5]];
    assert_eq!(shapes, expected);
    // Five single rows have settled into one run beside the newest.
    assert_eq!(tiers.settled().len(), 1);
    assert_eq!(tiers.sole(), None);
    let runs: Vec<&Run> = tiers.runs().collect();
    let all = merged(&runs, &mut |_| true, &mut Free).unwrap();
    let held: Vec<_> = rows_of(&all)
        .into_iter()
        .map(|(row, note)| (row[0], note))
        .collect();
    assert_eq!(held, [(0, 0), (1, 5), (2, 4), (3, 3), (4, 2), (5, 1)]);
    tiers.replace(all.clone(), &mut Free);
    assert_eq!(tiers.sole(), Some(&all));
}

/// A merge reads runs as one run in the order of their rows. It leaves out
/// the rows `keep` refuses and a run of another arity, and it spends the
/// lines it reads and the lines it stores.
#[test]
fn a_merge_keeps_order_and_leaves_out_refused_rows() {
    let odd = run_of(2, &[&[1, 9], &[3, 0], &[5, 5]], 10);
    let even = run_of(2, &[&[0, 2], &[4, 4]], 20);
    let other = run_of(1, &[&[2]], 30);
    let mut steps = 0;
    let mut keep = |note| note != 11;
    let whole = merged(
        &[&odd, &other, &even],
        &mut keep,
        &mut Counting {
            steps: &mut steps,
            joins: &mut 0,
        },
    )
    .unwrap();
    let expected = [
        (vec![0, 2], 20),
        (vec![1, 9], 10),
        (vec![4, 4], 21),
        (vec![5, 5], 12),
    ];
    assert_eq!(rows_of(&whole), expected);
    assert_eq!(steps, odd.lines() + even.lines() + whole.lines());
}

/// The sort orders candidates by row and keeps the candidates of one row in
/// the order they were added, both below and above the count it sorts by
/// comparison, and it spends the passes it makes. The run of the candidates
/// leaves out the rows a held run holds, asks which candidate of each other
/// row to keep and annotates the rows from the number it is given.
#[test]
fn candidates_sort_by_row_and_keep_the_order_they_were_added() {
    let held = run_of(2, &[&[0, 0], &[0, 1]], 0);
    for count in [30_u32, 300] {
        let rows: Vec<[u32; 2]> = (0..count).map(|at| [at % 13 * 70_001, at % 2]).collect();
        let mut records = Records::new(2);
        for row in &rows {
            records.push(row, &mut Free).unwrap();
        }
        assert_eq!(records.len(), u64::from(count));
        let mut steps = 0;
        let sorted = records
            .sort(&mut Counting {
                steps: &mut steps,
                joins: &mut 0,
            })
            .unwrap();
        // Thirty records are sorted by comparison for two passes. Three
        // hundred are read once, and the four bytes of their rows that
        // differ are counted in one pass and 32 lines each and move the
        // records for two passes each.
        let pass = lines(16 * u64::from(count));
        let by_bytes = pass + (pass + 32 * 4) + 4 * 2 * pass;
        assert_eq!(steps, if count > 32 { by_bytes } else { 2 * pass });
        let mut pick = |group: &[u64], _: &mut _| {
            assert!(group.is_sorted());
            Ok::<_, Infallible>(group[group.len() - 1])
        };
        let (run, chosen) = sorted.run(&[&held], 100, &mut pick, &mut Free).unwrap();
        let mut groups: BTreeMap<[u32; 2], Vec<u64>> = BTreeMap::new();
        for (number, row) in rows.iter().enumerate().filter(|(_, row)| row[0] != 0) {
            groups.entry(*row).or_default().push(number as u64);
        }
        let expected: Vec<_> = groups.keys().map(|row| row.to_vec()).zip(100..).collect();
        assert_eq!(rows_of(&run), expected);
        let last: Vec<u64> = groups
            .values()
            .map(|group| group[group.len() - 1])
            .collect();
        assert_eq!(chosen, last);
    }
}

/// What a pattern reads row by row: each binding one binding extends to
/// over the rows of some runs, with the annotation of the row.
fn reference(
    pattern: &[Slot<u32>],
    runs: &[&Run],
    binding: &[Option<u32>],
) -> Vec<(Vec<Option<u32>>, u64)> {
    let mut found = Vec::new();
    for run in runs {
        for (row, note) in rows_of(run) {
            let mut next = binding.to_vec();
            let agrees = |(slot, &value): (&Slot<u32>, &u32)| match *slot {
                Slot::Constant(id) => id == value,
                Slot::Variable(variable) => next
                    .get_mut(usize::try_from(variable).unwrap())
                    .is_some_and(|held| *held.get_or_insert(value) == value),
            };
            if pattern.len() == row.len() && pattern.iter().zip(&row).all(agrees) {
                found.push((next, note));
            }
        }
    }
    found
}

/// Every solution in order: the value of each variable and the annotation
/// of the row each literal reads.
fn solved(solutions: &Solutions, literals: usize) -> Vec<(Vec<Option<u32>>, Vec<u64>)> {
    let mut probe = solutions.probe();
    let mut all = Vec::new();
    for at in 0..solutions.len() as u64 {
        let values = (0..3).map(|variable| probe.value(variable, at, &mut Free).unwrap());
        let values = values.collect();
        let facts = (0..literals).map(|literal| probe.fact(literal, at, &mut Free).unwrap());
        all.push((values, facts.map(Option::unwrap).collect()));
    }
    all
}

/// The step of a join extends every solution by the rows a pattern reads,
/// in the order of the solutions, then the runs, then the rows, exactly as
/// reading the rows one by one does. The bodies bind a variable by a row,
/// read a bound variable and a constant both before and after a position
/// that binds, read one variable at two positions of a row, read a row of
/// no position and name a variable beyond the width.
#[test]
fn a_join_step_reads_what_reading_row_by_row_reads() {
    let old = run_of(2, &[&[0, 1], &[1, 1], &[1, 2], &[2, 0], &[3, 3]], 0);
    let new = run_of(2, &[&[0, 2], &[2, 2], &[2, 3]], 5);
    let wide = run_of(3, &[&[1, 1, 1]], 8);
    let unit = run_of(0, &[&[]], 9);
    let runs = [&old, &wide, &new, &unit];
    let (x, y, z) = (Slot::Variable(0), Slot::Variable(1), Slot::Variable(2));
    let two = Slot::Constant(2);
    let bodies: [&[&[Slot<u32>]]; 6] = [
        &[&[x, y], &[y, z]],
        &[&[x, y], &[z, x]],
        &[&[x, x], &[x, y]],
        &[&[two, y], &[z, two]],
        &[&[x, y], &[], &[y, z]],
        &[&[x, y], &[y, Slot::Variable(3)]],
    ];
    for body in bodies {
        let mut solutions = Solutions::start(3, &mut Free).unwrap();
        let mut expected = vec![(vec![None; 3], Vec::new())];
        for (literal, pattern) in body.iter().enumerate() {
            solutions = solutions.extend(pattern, &runs, &mut Free).unwrap();
            let mut next = Vec::new();
            for (binding, facts) in &expected {
                for (binding, note) in reference(pattern, &runs, binding) {
                    next.push((binding, [&facts[..], &[note]].concat()));
                }
            }
            expected = next;
            assert_eq!(solved(&solutions, literal + 1), expected, "{body:?}");
        }
    }
}

/// Solutions are in the order of the rows their literals read while each
/// step reads one run that has rows, and a step over two such runs ends
/// that. A run of another arity has no row for the pattern.
#[test]
fn solutions_stay_in_row_order_while_each_step_reads_one_run() {
    let old = run_of(2, &[&[0, 1], &[1, 2]], 0);
    let new = run_of(2, &[&[1, 0]], 2);
    let wide = run_of(3, &[&[1, 1, 1]], 3);
    let (x, y, z) = (Slot::Variable(0), Slot::Variable(1), Slot::Variable(2));
    let one = Solutions::start(3, &mut Free)
        .unwrap()
        .extend(&[x, y], &[&old, &wide], &mut Free)
        .unwrap();
    assert!(one.ordered());
    assert_eq!(one.len(), 2);
    let two = one.extend(&[y, z], &[&old, &new], &mut Free).unwrap();
    assert!(!two.ordered());
}

/// The head of a rule reads one candidate row from each solution, and the
/// candidates of one row are numbered in the order of the solutions. A
/// head that names a variable no literal bound adds no candidate.
#[test]
fn a_head_reads_a_candidate_from_each_solution() {
    let edges = run_of(2, &[&[0, 1], &[1, 2], &[2, 1], &[3, 1]], 0);
    let (x, y, z) = (Slot::Variable(0), Slot::Variable(1), Slot::Variable(2));
    let first = Solutions::start(3, &mut Free)
        .unwrap()
        .extend(&[x, y], &[&edges], &mut Free)
        .unwrap();
    let solutions = first.extend(&[y, z], &[&edges], &mut Free).unwrap();
    let mut records = Records::new(3);
    records
        .extend(&solutions, &[z, Slot::Constant(8), y], &mut Free)
        .unwrap();
    assert_eq!(records.len(), solutions.len() as u64);
    records
        .extend(&solutions, &[z, Slot::Variable(9), y], &mut Free)
        .unwrap();
    assert_eq!(records.len(), solutions.len() as u64);
    let sorted = records.sort(&mut Free).unwrap();
    let mut pick = |group: &[u64], _: &mut _| Ok::<_, Infallible>(group[0]);
    let (run, chosen) = sorted.run(&[], 0, &mut pick, &mut Free).unwrap();
    let mut least: BTreeMap<Vec<u32>, u64> = BTreeMap::new();
    for (number, (values, _)) in solved(&solutions, 2).iter().enumerate() {
        let row = vec![values[2].unwrap(), 8, values[1].unwrap()];
        least.entry(row).or_insert(number as u64);
    }
    let rows: Vec<_> = rows_of(&run).into_iter().map(|(row, _)| row).collect();
    assert_eq!(rows, least.keys().cloned().collect::<Vec<_>>());
    assert_eq!(chosen, least.values().copied().collect::<Vec<_>>());
    assert!(rows.len() < solutions.len());
}

/// An account that counts under a step ceiling.
struct Stepped<'a> {
    left: u64,
    counted: Counting<'a>,
}

impl Account for Stepped<'_> {
    type Stop = ();

    fn spend(&mut self, steps: u64) -> Result<(), ()> {
        self.left = self.left.checked_sub(steps).ok_or(())?;
        Ok(())
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), ()> {
        let Ok(()) = self.counted.hold(quantity, amount);
        Ok(())
    }

    fn release(&mut self, _: Quantity, _: u64) {}
}

/// A join must pay for its rule-sized lists even when it has no run
/// to read. With one matching row the search must also fit before it
/// can count that row, and the result must fit before delivery.
#[test]
fn a_join_reserves_its_buffers_before_use() {
    let start = Solutions::start(7, &mut Free).unwrap();
    let pattern = [Slot::Constant(1)];
    let run = run_of(1, &[&[1]], 0);
    let attempt = |runs: &[&Run], left| {
        let (mut steps, mut joins) = (0, 0);
        let counted = Counting {
            steps: &mut steps,
            joins: &mut joins,
        };
        let mut account = Stepped { left, counted };
        let outcome = start.extend(&pattern, runs, &mut account);
        (outcome.map(|result| result.len()), joins)
    };
    // Seven variable positions twice and the one pattern position.
    assert_eq!(attempt(&[], 14), (Err(()), 0));
    assert_eq!(attempt(&[], 15), (Ok(0), 0));

    // Eighteen steps through the first row, then three lines of
    // traffic and eight result columns.
    assert_eq!(attempt(&[&run], 17), (Err(()), 0));
    assert_eq!(attempt(&[&run], 28), (Err(()), 1));
    assert_eq!(attempt(&[&run], 29), (Ok(1), 1));

    // A second run adds one entry to setup and six to the search, so the
    // first row takes 25 steps. The seek of the second run is one more.
    let second = run_of(1, &[&[1]], 1);
    assert_eq!(attempt(&[&run, &second], 24), (Err(()), 0));
    assert_eq!(attempt(&[&run, &second], 25), (Err(()), 1));
    assert_eq!(attempt(&[&run, &second], 26), (Err(()), 2));
}

/// INVARIANT: the solutions a body starts from and the first read of
/// finished solutions pay for the width of the rule before they take it. An
/// account one step short of that width gets neither. Either read can be the
/// first, and only that one pays the width. A refused read leaves nothing
/// paid: the width is due again after the width is refused, and the line
/// after the line is refused.
#[test]
fn a_start_and_a_probe_reserve_the_width_of_the_rule() {
    let within = |left| {
        let (steps, joins) = (&mut 0, &mut 0);
        let counted = Counting { steps, joins };
        Solutions::start(7, &mut Stepped { left, counted }).is_ok()
    };
    assert_eq!((within(6), within(7)), (false, true));

    let run = run_of(1, &[&[1]], 0);
    let start = Solutions::start(7, &mut Free).unwrap();
    let found = start.extend(&[Slot::Variable(0)], &[&run], &mut Free);
    let found = found.unwrap();
    // Tries a read under a ceiling and tells what the ceiling has left.
    let within = |probe: &mut Probe<'_>, fact: bool, left| {
        let (steps, joins) = (&mut 0, &mut 0);
        let counted = Counting { steps, joins };
        let mut account = Stepped { left, counted };
        let read = if fact {
            probe.fact(0, 0, &mut account).map(|note| note == Some(0))
        } else {
            let value = probe.value(0, 0, &mut account);
            value.map(|value| value == Some(1))
        };
        read.map(|agrees| (agrees, account.left))
    };
    // Seven variables and one literal, then one line for each column.
    for fact in [false, true] {
        let mut probe = found.probe();
        assert_eq!(within(&mut probe, fact, 7), Err(()));
        assert_eq!(within(&mut probe, fact, 7), Err(()));
        assert_eq!(within(&mut probe, fact, 8), Err(()));
        assert_eq!(within(&mut probe, fact, 0), Err(()));
        assert_eq!(within(&mut probe, fact, 1), Ok((true, 0)));
        assert_eq!(within(&mut probe, fact, 0), Ok((true, 0)));
        assert_eq!(within(&mut probe, !fact, 0), Err(()));
        assert_eq!(within(&mut probe, !fact, 1), Ok((true, 0)));
        assert_eq!(within(&mut found.probe(), fact, 9), Ok((true, 0)));
    }

    // Solutions of no width have no list to pay for.
    let none = Solutions::start(0, &mut Free).unwrap();
    let mut probe = none.probe();
    let mut account = Refusing { held: 0, left: 1 };
    assert_eq!(probe.value(0, 0, &mut account), Ok(None));
    assert_eq!(probe.fact(0, 0, &mut account), Ok(None));
}

/// INVARIANT: a join that a step ceiling interrupts has counted the rows it
/// found before the stop. A pattern finds two rows in one run and three in
/// the next. A join that counted its rows once at the end would state none
/// when the search of the second run stops.
#[test]
fn an_interrupted_join_counts_the_rows_it_found() {
    let first = run_of(2, &[&[0, 1], &[1, 1], &[1, 2]], 0);
    let second = run_of(2, &[&[1, 3], &[1, 4], &[1, 5], &[2, 1]], 3);
    let pattern = [Slot::Constant(1), Slot::Variable(0)];
    let start = Solutions::start(1, &mut Free).unwrap();
    let mut counted = Vec::new();
    for left in 0.. {
        let (mut steps, mut joins) = (0, 0);
        let account = Counting {
            steps: &mut steps,
            joins: &mut joins,
        };
        let mut account = Stepped {
            left,
            counted: account,
        };
        let found = start.extend(&pattern, &[&first, &second], &mut account);
        counted.push(joins);
        if let Ok(found) = found {
            assert_eq!(found.len(), 5);
            break;
        }
    }
    assert!(counted.is_sorted());
    counted.dedup();
    assert_eq!(counted, [0, 2, 5]);

    // Refuse each reservation in turn. Every failed attempt discards
    // its working lists, including a stop while building the result.
    for left in 0.. {
        let mut account = Refusing { held: 0, left };
        if let Ok(found) = start.extend(&pattern, &[&first, &second], &mut account) {
            assert_eq!(account.held, found.memory());
            break;
        }
        assert_eq!(account.held, 0);
    }
}

/// An account of memory that refuses one of its reservations, by its
/// number from zero.
struct Refusing {
    held: u64,
    left: usize,
}

impl Refusing {
    /// An account that refuses nothing.
    const fn never() -> Self {
        Self {
            held: 0,
            left: usize::MAX,
        }
    }

    fn count(&mut self) -> Result<(), ()> {
        self.left = self.left.checked_sub(1).ok_or(())?;
        Ok(())
    }
}

impl Account for Refusing {
    type Stop = ();

    fn spend(&mut self, _: u64) -> Result<(), ()> {
        self.count()
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), ()> {
        self.count()?;
        if quantity == Quantity::Memory {
            self.held += amount;
        }
        Ok(())
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        if quantity == Quantity::Memory {
            self.held = self.held.checked_sub(amount).expect("it was held");
        }
    }
}

/// INVARIANT: what an operator leaves held is the memory of what it
/// returns. Each step here adds its result to the level and nothing else:
/// more candidates than the sort compares one by one, their sort, the run of
/// them, a join, and the same join with a comparison row by row. A
/// temporary list that was not given back would keep the level above the
/// sum.
#[test]
fn an_operator_leaves_the_memory_of_its_result_held() {
    let mut account = Refusing::never();
    for rows in [3_u32, 5000] {
        let mut records = Records::new(2);
        for at in 0..rows {
            let row = [at * 7 % rows, at % 5];
            records.push(&row, &mut account).unwrap();
        }
        assert_eq!(account.held, records.memory());
        let sorted = records.sort(&mut account).unwrap();
        assert_eq!(account.held, sorted.memory());
        let mut pick = |group: &[u64], _: &mut _| Ok::<_, ()>(group[0]);
        let (run, kept) = sorted.run(&[], 0, &mut pick, &mut account).unwrap();
        let listed = bytes_of::<u64>(kept.capacity());
        assert_eq!(account.held, sorted.memory() + run.memory() + listed);
        account.release(Quantity::Memory, sorted.memory() + listed);

        let start = Solutions::start(2, &mut account).unwrap();
        for first in [Slot::Variable(0), Slot::Variable(1)] {
            let pattern = [first, Slot::Variable(1)];
            let found = start.extend(&pattern, &[&run], &mut account).unwrap();
            assert!(!found.is_empty());
            let mut heads = Records::new(1);
            let head = [Slot::Variable(1)];
            heads.extend(&found, &head, &mut account).unwrap();
            let kept = run.memory() + start.memory();
            assert_eq!(account.held, kept + found.memory() + heads.memory());
            account.release(Quantity::Memory, found.memory() + heads.memory());
        }
        account.release(Quantity::Memory, start.memory() + run.memory());
        assert_eq!(account.held, 0);
    }
}

/// INVARIANT: tiers hold the memory of their runs and no more after every
/// push, and the merge of a push is held beside the runs it reads until the
/// push is installed. A merge that is refused at any of its reservations
/// leaves the tiers and their rows as they were, and the push then succeeds.
#[test]
fn an_interrupted_merge_changes_no_run() {
    let mut account = Refusing::never();
    let mut tiers = Tiers::default();
    let mut merges = 0;
    for at in 0..9_u32 {
        let rows: Vec<[u32; 1]> = (0..50).map(|row| [row * 16 + at]).collect();
        let rows: Vec<&[u32]> = rows.iter().map(|row| &row[..]).collect();
        let run = run_of(1, &rows, u64::from(at) * 50);
        // Every copy requests what the first requests, and can request less
        // than the run.
        let copy = run.clone();
        account.hold(Quantity::Memory, copy.memory()).unwrap();
        let before = tiers.clone();
        let mut refused = 0;
        loop {
            let mut limited = Refusing {
                held: account.held,
                left: refused,
            };
            let Ok(push) = tiers.push(run.clone(), &mut limited) else {
                assert_eq!(tiers, before);
                refused += 1;
                continue;
            };
            let beside = limited.held - account.held;
            tiers.install(push, &mut limited);
            assert_eq!(limited.held, tiers.memory());
            merges += u64::from(beside > 0 && refused > 4);
            account = Refusing {
                held: limited.held,
                left: usize::MAX,
            };
            break;
        }
        assert_eq!(tiers.rows(), 50 * (u64::from(at) + 1));
    }
    assert!(merges > 2);
    let runs: Vec<&Run> = tiers.runs().collect();
    let all = merged(&runs, &mut |_| true, &mut account).unwrap();
    assert_eq!(account.held, tiers.memory() + all.memory());
    assert_eq!(rows_of(&all).len(), 450);
    tiers.replace(all, &mut account);
    assert_eq!(account.held, tiers.memory());
}
