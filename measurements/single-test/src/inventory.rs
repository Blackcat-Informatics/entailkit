// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Admit replay evidence before projecting away authorization masks.

use super::{Budget, Charge, Fault};

pub(super) const PRICE: [u8; 7] = [0, 1, 1, 1, 2, 2, 3];
pub(super) const CHALLENGE: u8 = 6;

#[derive(Clone, Copy)]
pub(super) struct Reading {
    pub rival: u8,
    pub file: u8,
    pub strict: bool,
}

pub(super) fn colors() -> [Reading; 6] {
    std::array::from_fn(|i| {
        let rival = [0, 1, 2][i / 2];
        Reading {
            rival,
            file: rival,
            strict: i % 2 == 1,
        }
    })
}

/// The intervention sets a request for a second inspection. Only an
/// oversight then changes the observed file into a correction.
#[derive(Clone, Copy)]
pub(super) enum Model {
    Reinspect,
}

#[derive(Clone, Copy)]
pub(super) struct Domain {
    pub permitted: u8,
    pub model: Option<Model>,
    pub unknown: u8,
    pub complete_rivals: bool,
    pub complete_tests: bool,
}

impl Domain {
    pub(super) fn observations(inventory: u8) -> Self {
        Self {
            // Looking up the generating mechanism is forbidden at any price.
            permitted: inventory & 0x3e,
            model: None,
            unknown: 0,
            complete_rivals: true,
            complete_tests: true,
        }
    }

    pub(super) fn challenge() -> Self {
        Self {
            permitted: 0x7e,
            model: Some(Model::Reinspect),
            ..Self::observations(63)
        }
    }
}

fn assignment(id: u16, clear: bool, shape: u8, condition: u8) -> Option<(Reading, u8)> {
    let [low, rival] = id.to_le_bytes();
    let file = low / 64;
    let mask = (low / 2) % 32;
    let strict = low % 2 == 1;
    let (source, coupled) = [(0, 4), (1, 1), (2, 2), (1, 8)][usize::from(rival)];
    if file != source
        || (file == 1 && (clear || shape & 1 == 0))
        || (file == 2 && strict && mask & 16 == 0)
        || (shape & 2 != 0 && mask & coupled == 0)
        || (shape & 4 == 0 && mask >= 8)
        || (condition != 0 && mask & condition == 0)
    {
        return None;
    }
    // Permission requires standing, manual or a countersigned request.
    // At most one standing or manual grant may occur. A bare request fails.
    match (mask & 9, mask & 6) {
        (9, _) | (_, 2) | (0, 0 | 4) => None,
        _ => {
            let flags = 19 + 4 * u8::from(file == 1) + 8 * u8::from(strict);
            Some((
                Reading {
                    rival,
                    file,
                    strict,
                },
                flags,
            ))
        }
    }
}

pub(super) fn admit(
    input: &mut &[u8],
    clear: bool,
    shape: u8,
    condition: u8,
    budget: &mut Budget,
) -> Result<Vec<Reading>, Fault> {
    budget.pay(Charge::Prepare, 1)?;
    let bytes = input.split_off(..2).ok_or(Fault::Coverage)?;
    let len = u16::from_le_bytes([bytes[0], bytes[1]]);
    budget.pay(Charge::Check, u32::from(len))?;
    let proof = input.split_off(..usize::from(len)).ok_or(Fault::Coverage)?;
    let (head, mut body) = proof.split_at_checked(10).ok_or(Fault::Coverage)?;
    if head[..8] != [1, 1, 14, 0, u8::from(clear), shape, condition, 0]
        || body.get(..2) != Some(&head[8..10])
    {
        return Err(Fault::Coverage);
    }
    let mut rows = Vec::new();
    for id in 0..1024 {
        budget.pay(Charge::Check, 1)?;
        if let Some((row, marks)) = assignment(id, clear, shape, condition) {
            let [low, high] = id.to_le_bytes();
            body = body
                .strip_prefix(&[low, high, marks])
                .ok_or(Fault::Coverage)?;
            rows.push(row);
        }
    }
    if !body.is_empty() || rows.is_empty() {
        return Err(Fault::Coverage);
    }
    Ok(rows)
}
