// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

use super::*;

fn funded() -> Meter {
    Meter {
        left: 4096,
        ..Meter::default()
    }
}

fn population() -> Request {
    Request {
        view: View {
            domain: Domain::Population,
            x: 100,
            y: 0,
        },
        condition: 0,
    }
}

#[test]
fn hiding_rank_and_year_permits_the_entire_product() {
    let q = population();
    let mut meter = funded();
    let proof = (0..24).collect::<Vec<_>>();
    assert_eq!(
        family::verify(q, &proof, false, &mut meter).unwrap(),
        (0xff_ffff_u64).to_le_bytes()
    );
    assert_eq!(
        family::verify(q, &proof[..23], false, &mut meter),
        Err(Fault::Coverage)
    );
    let mut attempted = family::prune(q, 7, &mut meter).unwrap();
    assert_eq!(
        family::exclusions(q, &attempted, 7, &mut meter).unwrap(),
        (0xffff_ff00_0000_u64).to_le_bytes()
    );
    attempted[3] = 1;
    assert_eq!(
        family::exclusions(q, &attempted, 7, &mut meter),
        Err(Fault::Witness)
    );
    assert!(matches!(
        requests("unknown", "100/0"),
        Err(Fault::UnknownLoss)
    ));
}

#[test]
fn a_stale_or_repeated_complement_cannot_narrow_a_different_request() {
    let mut q = population();
    q.condition = 1;
    let audit = q.binding();
    q.check_binding(&audit).unwrap();
    q.condition = 2;
    assert_eq!(q.check_binding(&audit), Err(Fault::Binding));
    assert_eq!(q.check_binding(&[]), Err(Fault::Binding));
    let mut foreign = q.binding();
    foreign[1] += 1;
    assert_eq!(q.check_binding(&foreign), Err(Fault::Binding));
}

#[test]
fn missing_rank_and_cyclic_graph_fail_universal_coverage() {
    let q = population();
    let mut meter = funded();
    let mut table = coverage::produce(q, 1, &mut meter).unwrap();
    coverage::check(q, 1, &table, &mut meter).unwrap();
    table[2] = 0;
    assert_eq!(
        coverage::check(q, 1, &table, &mut meter),
        Err(Fault::Coverage)
    );
    assert_eq!(
        coverage::check(q, 2, &[2, 0, 1, 0, 1, 2], &mut meter),
        Err(Fault::Witness)
    );
}

#[test]
fn ruling_out_every_field_requires_checked_collisions() {
    let mut meter = funded();
    let mut choice = inspect::Choice::new(population(), &mut meter).unwrap();
    choice.accept(&[2, 2, 0, 1], &mut meter).unwrap();
    assert_eq!(
        choice.accept(&[3, 2, 0, 1], &mut meter),
        Err(Fault::Witness)
    );
    assert_eq!(choice.answer()[0], 0);
    choice.accept(&[3, 2, 0, 8], &mut meter).unwrap();
    choice.accept(&[0, 3, 1], &mut meter).unwrap();
    assert_eq!(choice.answer()[0], 2);
}
