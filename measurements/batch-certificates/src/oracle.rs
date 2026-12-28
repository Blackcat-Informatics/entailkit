// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Compare a committed result with a new traversal. No witnesses are
//! carried forward, and no expected answer goes to the verifier.

use crate::model::{A, AC, B, BLOCK, CD, Checked, DENY, Fault, Graph, NONE, Row, flag, require};

fn label(name: &str) -> Checked<u8> {
    match name {
        "neither" => Ok(0),
        "supported" => Ok(1),
        "opposed" => Ok(2),
        "both" => Ok(3),
        _ => Err(Fault::Invalid),
    }
}

pub(crate) fn labels(name: &str, input: &str) -> Checked<Vec<u8>> {
    let mut answers = Vec::new();
    let mut active = false;
    for line in input.lines() {
        if let Some(rest) = line.strip_prefix("graph ") {
            active = rest.split_ascii_whitespace().next() == Some(name);
        } else if active && line.starts_with("settled ") {
            let (_, pair) = line.split_once(" reach=").ok_or(Fault::Invalid)?;
            let (reach, visible) = pair.split_once(" visible=").ok_or(Fault::Invalid)?;
            answers.push(label(reach)? | label(visible)? << 2);
        }
    }
    require(answers.len() == if name.ends_with("-512") { 0 } else { 7 })?;
    Ok(answers)
}

pub(crate) fn rebuilt(g: &Graph, s: u8) -> Vec<bool> {
    let mut out = vec![Vec::new(); g.n];
    for &(x, y) in &g.edges {
        out[x].push(y);
    }
    let mut reached = vec![false; g.n];
    let mut stack = Vec::new();
    let mut origins = [s & A != 0, s & B != 0, false, false];
    for (parent, child, link) in [(0, 2, AC), (2, 3, CD)] {
        origins[child] = origins[parent] && s & link != 0;
    }
    for source in origins {
        if source {
            stack.push(0);
        }
    }
    while let Some(x) = stack.pop() {
        if !reached[x] {
            reached[x] = true;
            stack.extend(&out[x]);
        }
    }
    let deny = s & DENY != 0;
    let visible = reached[g.n - 1] && s & BLOCK == 0;
    reached.extend([origins[2], origins[3], deny, visible, deny]);
    reached
}

pub(crate) fn compare(
    g: &Graph,
    s: u8,
    rows: &[Row],
    answer: u8,
    expected: Option<&u8>,
) -> Checked<()> {
    let truth = rebuilt(g, s);
    require(rows.iter().map(|&x| x != NONE).eq(truth.iter().copied()))?;
    let pair = |p: usize, d: usize| flag(truth[p]) + 2 * flag(truth[d]);
    let n = g.n;
    let target = pair(n - 1, n + 2) + 4 * pair(n + 3, n + 4);
    require(answer == target && expected.is_none_or(|&x| x == answer))
}
