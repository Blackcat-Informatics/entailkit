// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Independently enumerate input positions in authored order and unify
//! directly. Neither the search indexes nor their partitioning are used.

use crate::Result;
use crate::cases::{Case, Fact};
use crate::join::{self, Frame, Plan, Proof, Stats};

pub(crate) fn enumerate(case: &Case, after: bool) -> Vec<Proof> {
    fn visit(
        case: &Case,
        after: bool,
        depth: usize,
        proof: Proof,
        seen: [bool; 4],
        out: &mut Vec<Proof>,
    ) {
        let Some(atom) = case.body.get(depth) else {
            out.push(proof);
            return;
        };
        'fact: for (id, fact) in case.input.iter().enumerate() {
            if (fact.withdrawn && after)
                || (fact.pred, fact.negative) != (atom.pred, atom.negative)
                || (fact.readings >> proof.reading) & 1 == 0
            {
                continue;
            }
            let mut next = proof;
            let mut bound = seen;
            for (v, x) in atom.vars.into_iter().zip(fact.pair) {
                if seen[v] && proof.frame.values[v] != x {
                    continue 'fact;
                }
                next.frame.values[v] = x;
                bound[v] = true;
            }
            next.frame.ids[depth] = id;
            visit(case, after, depth + 1, next, bound, out);
        }
    }
    let mut out = Vec::new();
    for reading in 0..case.readings {
        visit(
            case,
            after,
            0,
            Proof {
                reading,
                frame: Frame::default(),
            },
            [false; 4],
            &mut out,
        );
    }
    out.sort_unstable();
    out
}

// Check the derivation against the raw claims even when the same
// substitution is already known from a different ordered list.
fn valid(case: &Case, after: bool, proof: &Proof) -> bool {
    if proof.reading >= case.readings {
        return false;
    }
    for (slot, atom) in case.body.iter().enumerate() {
        let Some(fact) = case.input.get(proof.frame.ids[slot]) else {
            return false;
        };
        if !(fact.pred == atom.pred
            && fact.negative == atom.negative
            && atom.vars.map(|v| proof.frame.values[v]) == fact.pair
            && (1 << proof.reading) & fact.readings != 0
            && !(after && fact.withdrawn))
        {
            return false;
        }
    }
    true
}

pub(crate) fn encode(proofs: &[Proof]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&proofs.len().to_le_bytes());
    for proof in proofs {
        bytes.push(proof.reading);
        for term in proof.frame.values {
            bytes.extend_from_slice(&term.to_le_bytes());
        }
        for id in proof.frame.ids {
            bytes.extend_from_slice(&id.to_le_bytes());
        }
    }
    bytes
}

pub(crate) fn checked(case: &Case, after: bool, proofs: &[Proof], expected: &[u8]) -> bool {
    proofs.iter().all(|p| valid(case, after, p)) && encode(proofs) == expected
}

pub(crate) fn controls() -> Result<()> {
    for cycle in [false, true] {
        for mask in 0..4096 {
            let mut case = Case::shape(cycle, true);
            for i in 0..12 {
                if mask & (1 << i) != 0 {
                    case.input.push(Fact {
                        pair: [(i / 2) % 2, i % 2],
                        pred: usize::try_from(i / 4)?,
                        negative: (4..8).contains(&i),
                        readings: 1,
                        withdrawn: i == 0,
                    });
                }
            }
            for after in [false, true] {
                let expected = enumerate(&case, after);
                for plan in Plan::ALL {
                    let found = join::run(&case, plan, after, &mut Stats::default())?;
                    assert_eq!(found, expected, "{mask} {cycle} {after} {plan:?}");
                    assert!(found.iter().all(|p| valid(&case, after, p)));
                }
            }
        }
    }

    let case = Case::new("cycle-16-shared")?;
    let full = enumerate(&case, false);
    let expected = encode(&full);
    assert!(checked(&case, false, &full, &expected));
    assert!(!checked(&case, false, &full[1..], &expected));
    let mut missing = full.clone();
    missing.retain(|p| p.frame.values[0] != 0);
    assert!(!checked(&case, false, &missing, &expected));
    let mut bad = full[0];
    assert!(case.input[bad.frame.ids[0]].withdrawn);
    assert!(!valid(&case, true, &bad));
    bad.reading = 3;
    assert!(!valid(&case, false, &bad));
    bad = full[0];
    bad.frame.ids[1] += 1;
    assert!(!valid(&case, false, &bad));
    bad = full[0];
    bad.frame.values[1] += 1;
    assert!(!valid(&case, false, &bad));
    bad = full[0];
    bad.frame.ids[0] = usize::MAX;
    assert!(!valid(&case, false, &bad));
    let clash = Case::new("clash")?;
    let mut swapped = enumerate(&clash, false)[0];
    swapped.frame.ids.swap(1, 2);
    assert!(!valid(&clash, false, &swapped));
    assert!(Case::new("cycle-16-merged").is_err());
    Ok(())
}
