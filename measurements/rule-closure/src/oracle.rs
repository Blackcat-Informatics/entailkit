// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Truth tables on two nodes. The low four bits are edge(0,0) through
//! edge(1,1) in row order. Bits four and five are positive reach and
//! bits six and seven are negative reach. Each combination is a world.

/// Intersect every assignment that satisfies the premises and the four
/// ground instances of each implication.
pub(crate) fn least(premises: u8) -> u8 {
    let mut intersection = u8::MAX;
    for world in 0..=u8::MAX {
        if world & premises != premises {
            continue;
        }
        let source = (world >> 4) | (world >> 6);
        let first = source & 1 != 0;
        let second = source & 2 != 0;
        let zero = (first && world & 1 != 0) || (second && world & 4 != 0);
        let one = (first && world & 2 != 0) || (second && world & 8 != 0);
        if (!zero || world & 16 != 0) && (!one || world & 32 != 0) {
            intersection &= world;
        }
    }
    intersection
}
