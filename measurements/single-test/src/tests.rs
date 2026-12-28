// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

use super::check::{NONE, OVERLAP, RANGE, Record, SETS, Status};
use super::inventory::{Domain, Reading, colors};
use super::search::{Method, Predictions, choose};
use super::{Budget, Fault};

fn grant(left: u32) -> Budget {
    Budget {
        left,
        ..Budget::default()
    }
}

#[test]
fn a_hidden_reading_invalidates_a_pointwise_separator() {
    let rows = colors();
    let mut candidate = Record::new(Domain::observations(63), &rows);
    let budget = &mut grant(1024);
    for (proof, fault) in [
        ([0, SETS, 1, 2, 4, 0], Fault::Permission),
        ([3, SETS, 1, 2, 4, 0], Fault::Prediction),
        ([4, SETS, 1, 2, 0, 0], Fault::Prediction),
        ([3, OVERLAP, 0, 0, 2, 0], Fault::Witness),
        ([3, OVERLAP, 0, 0, 0, 0], Fault::Witness),
        ([4, RANGE, 2, 0, 0, 0], Fault::Bound),
    ] {
        assert_eq!(candidate.accept(proof, budget), Err(fault));
    }
    candidate.accept([4, SETS, 1, 2, 4, 0], budget).unwrap();
    assert_eq!(candidate.summary(), [0, 1, 2, 16, 1]);
    for t in [1, 2] {
        candidate.accept([t, RANGE, 2, 0, 0, 0], budget).unwrap();
    }
    candidate.accept([3, OVERLAP, 0, 0, 3, 0], budget).unwrap();
    assert_eq!(candidate.summary(), [0, 2, 2, 16, 4]);
    candidate.accept([5, SETS, 1, 2, 4, 0], budget).unwrap();
    assert_eq!(candidate.summary(), [1, 2, 2, 48, 5]);
}

#[test]
fn a_checked_incumbent_survives_a_stop_before_the_cheaper_overlap() {
    let rows = colors();
    let domain = Domain::observations(25);
    let solve = |amount| {
        let mut r = Record::new(domain, &rows);
        let outcome = choose(
            Method::Split,
            &mut Predictions::new(true),
            &mut r,
            &mut grant(amount),
        );
        (outcome, r.summary())
    };
    // Reserve the work of the uninterrupted run except its last delivery.
    let mut reference = Record::new(domain, &rows);
    let mut meter = grant(1024);
    choose(
        Method::Split,
        &mut Predictions::new(true),
        &mut reference,
        &mut meter,
    )
    .unwrap();
    let cost = 1024 - meter.left;
    assert_eq!(solve(cost - 1), (Err(Fault::Exhausted), [0, 1, 2, 16, 1]));
    assert_eq!(solve(cost), (Ok(()), [1, 2, 2, 16, 2]));
}

#[test]
fn an_open_inventory_or_prediction_cannot_prove_impossibility() {
    let rows = colors();
    let domain = Domain::observations(9);
    let decide = |d, family: &[Reading]| {
        let mut r = Record::new(d, family);
        choose(
            Method::Scan,
            &mut Predictions::new(false),
            &mut r,
            &mut grant(1024),
        )
        .unwrap();
        r.status()
    };
    assert_eq!(decide(domain, &[]), Status::NoRivals);
    assert_eq!(decide(domain, &rows[..2]), Status::Unique);
    assert_eq!(decide(domain, &rows), Status::Impossible);
    assert_eq!(
        decide(
            Domain {
                complete_tests: false,
                ..domain
            },
            &rows
        ),
        Status::IncompleteTests
    );
    assert_eq!(
        decide(
            Domain {
                complete_rivals: false,
                ..domain
            },
            &rows
        ),
        Status::IncompleteRivals
    );
    assert_eq!(
        decide(
            Domain {
                unknown: 8,
                ..domain
            },
            &rows
        ),
        Status::Unknown
    );
}

#[test]
fn an_intervention_needs_a_model_even_when_the_audit_fails() {
    let mut rows = colors().to_vec();
    rows.push(Reading {
        rival: 3,
        file: 1,
        strict: false,
    });
    let missing = Domain {
        model: None,
        ..Domain::challenge()
    };
    for (domain, status, best) in [
        (Domain::observations(63), Status::Impossible, NONE),
        (missing, Status::NoModel, NONE),
        (Domain::challenge(), Status::Minimum, 3),
    ] {
        let mut record = Record::new(domain, &rows);
        choose(
            Method::Bound,
            &mut Predictions::new(true),
            &mut record,
            &mut grant(1024),
        )
        .unwrap();
        assert_eq!(record.status(), status);
        assert_eq!(record.summary()[2], best);
    }
}
