// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Qualify a finite witness set by checking both membership and coverage.
//! The checker receives its policy independently of the certificate.

use std::io::{self, Read, Write};

const STANDING: u8 = 1;
const REQUEST: u8 = 2;
const SIGNATURE: u8 = 4;
const MANUAL: u8 = 8;
const VERIFY: u8 = 16;
const ROWS: usize = 4 * 3 * 32 * 2;
const WIDTH: usize = 6;
const HEADER: usize = 5;

type Witness = [u8; WIDTH];

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Header,
    Malformed,
    Duplicate(Witness),
    Unsupported(Witness),
    Missing(Witness),
    BadExclusion,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Fault {}

fn cost(h: u8) -> u8 {
    [2, 1, 1, 3, 1]
        .iter()
        .enumerate()
        .filter(|(i, _)| h & (1 << i) != 0)
        .map(|(_, v)| v)
        .sum()
}

fn integrity(h: u8) -> bool {
    let exclusive = h & STANDING == 0 || h & MANUAL == 0;
    let signed = h & REQUEST == 0 || h & SIGNATURE != 0;
    exclusive && signed
}

// Only an integrity failure that persists through all extensions can
// justify pruning. The five-bit domain permits a direct coverage check.
fn excludes_extensions(h: u8) -> bool {
    (0..32)
        .filter(|&other| other & h == h)
        .all(|other| !integrity(other))
}

fn forward(m: u8, s: u8, h: u8, r: u8, clear: bool) -> Option<Witness> {
    if m >= 4 || s >= 3 || h >= 32 || r >= 2 || !integrity(h) {
        return None;
    }
    let original = s != 2;
    let opposed = s == 1;
    let linked = s == 2;
    let compatible = match m {
        0 => original && !opposed,
        1 | 3 => original && opposed,
        2 => linked,
        _ => false,
    };
    let reads_pass = original || (linked && (r == 0 || h & VERIFY != 0));
    let permits = h & STANDING != 0 || h & MANUAL != 0 || (h & REQUEST != 0 && h & SIGNATURE != 0);
    if !compatible || !permits || !reads_pass || (clear && opposed) {
        return None;
    }
    let signs = 1 + 2 * u8::from(opposed);
    Some([m, s, h, r, signs, cost(h)])
}

fn index(m: u8, s: u8, h: u8, r: u8) -> usize {
    ((usize::from(m) * 3 + usize::from(s)) * 32 + usize::from(h)) * 2 + usize::from(r)
}

struct Covered([bool; ROWS]);

fn verify(data: &[u8], clear: bool) -> Result<Covered, Fault> {
    if !data.starts_with(b"JR01") || data.get(4) != Some(&u8::from(clear)) {
        return Err(Fault::Header);
    }
    let body = &data[HEADER..];
    if body.len() > ROWS * WIDTH || !body.len().is_multiple_of(WIDTH) {
        return Err(Fault::Malformed);
    }
    let mut found = [false; ROWS];
    for &row in body.as_chunks::<WIDTH>().0 {
        let [m, s, h, r, _, _] = row;
        if forward(m, s, h, r, clear) != Some(row) {
            return Err(Fault::Unsupported(row));
        }
        let seen = &mut found[index(m, s, h, r)];
        if *seen {
            return Err(Fault::Duplicate(row));
        }
        *seen = true;
    }
    // An accepted proof must cover all readings of every compatible
    // origin, including nonminimal and nonoptimal hypotheses.
    for m in 0..4 {
        for s in 0..3 {
            for h in 0..32 {
                for r in 0..2 {
                    if !found[index(m, s, h, r)]
                        && let Some(row) = forward(m, s, h, r, clear)
                    {
                        return Err(Fault::Missing(row));
                    }
                }
            }
        }
    }
    Ok(Covered(found))
}

impl Covered {
    fn answers(&self, m: u8, s: u8, every: bool) -> u32 {
        let mut set = 0;
        for h in 0..32 {
            let [a, b] = [0, 1].map(|r| self.0[index(m, s, h, r)]);
            let matches = if every { a && b } else { a || b };
            if matches {
                set |= 1 << h;
            }
        }
        set
    }
}

fn members(bits: u32) -> impl Iterator<Item = u8> {
    (0..32).filter(move |h| bits & (1 << h) != 0)
}

fn classify(set: u32) -> (u32, u32) {
    let least = members(set).map(cost).min();
    let (mut minimal, mut cheapest) = (0, 0);
    for h in members(set) {
        if !members(set).any(|k| k != h && k & h == k) {
            minimal |= 1 << h;
        }
        if Some(cost(h)) == least {
            cheapest |= 1 << h;
        }
    }
    (minimal, cheapest)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [policy] = args.as_slice() else {
        return Err(Fault::Header.into());
    };
    let clear = match policy.as_str() {
        "support" => false,
        "clear" => true,
        _ => return Err(Fault::Header.into()),
    };
    let mut data = Vec::new();
    let maximum = HEADER + WIDTH * ROWS;
    io::stdin()
        .lock()
        .take((maximum + 1) as u64)
        .read_to_end(&mut data)?;
    let checked = verify(&data, clear)?;
    if !excludes_extensions(STANDING | MANUAL) || excludes_extensions(REQUEST) {
        return Err(Fault::BadExclusion.into());
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "the finite checker owns its result pipe"
    )]
    let mut out = io::stdout().lock();
    for m in 0..4 {
        for s in 0..3 {
            for every in [false, true] {
                let set = checked.answers(m, s, every);
                let (minimal, cheapest) = classify(set);
                let quantifier = if every { "every" } else { "some" };
                writeln!(out, "{m} {s} {quantifier} {set} {minimal} {cheapest}")?;
            }
        }
    }
    out.flush()?;
    Ok(())
}
