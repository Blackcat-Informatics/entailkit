// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The same batch step as the production round. Restore all occurrences
//! of each distinct row from its run annotation before returning proofs.

use std::convert::Infallible;

use crate::{
    Result,
    cases::Case,
    join::{Frame, Index, Proof, Row, Stats, expand},
};
use entailkit_core::{Account, Quantity};
use entailkit_relations::{Records, Slot, Solutions};

/// An account without ceilings. The study counts the work of each plan
/// itself.
struct Unmetered;

impl Account for Unmetered {
    type Stop = Infallible;

    fn spend(&mut self, _: u64) -> std::result::Result<(), Infallible> {
        Ok(())
    }

    fn hold(&mut self, _: Quantity, _: u64) -> std::result::Result<(), Infallible> {
        Ok(())
    }

    fn release(&mut self, _: Quantity, _: u64) {}
}

pub(crate) fn extend(
    case: &Case,
    indexes: &[&Index],
    reading: u8,
    mut bytes: usize,
    stats: &mut Stats,
    out: &mut Vec<Proof>,
) -> Result<()> {
    let mut offsets = Vec::new();
    let mut solutions = Solutions::start(case.width(), &mut Unmetered)?;
    let mut old = (0, 0);
    let mut bound = 0_u8;
    for (slot, index) in indexes.iter().enumerate() {
        let atom = case.body[slot];
        let p = u32::try_from(atom.pred)?;
        let mut records = Records::new(case.arity);
        for row in &index.rows {
            let [x, y] = row.pair;
            records.push(&[x, p, y, 0][..case.arity], &mut Unmetered)?;
        }
        let (run, chosen) = records.sort(&mut Unmetered)?.run(
            &[],
            0,
            &mut |group, _| Ok::<_, Infallible>(group[0]),
            &mut Unmetered,
        )?;
        bytes += chosen.len() * size_of::<u64>();
        stats.index = stats.index.max(bytes + usize::try_from(run.bytes())?);
        offsets.push(chosen);
        let [a, b] = atom.vars;
        let pattern = [
            Slot::Variable(u32::try_from(a)?),
            Slot::Constant(p),
            Slot::Variable(u32::try_from(b)?),
            Slot::Constant(0),
        ];
        solutions = solutions.extend(&pattern[..case.arity], &[&run], &mut Unmetered)?;
        if solutions.is_empty() {
            return Ok(());
        }
        if slot + 1 < indexes.len() {
            bound |= (1 << a) | (1 << b);
            let width = usize::try_from(bound.count_ones())? * 4 + (slot + 1) * 8;
            let rows = solutions.len();
            stats.peak(old.0 + rows, old.1 + rows * width);
            old = (rows, rows * width);
        }
    }
    let mut probe = solutions.probe(&mut Unmetered)?;
    for at in 0..u64::try_from(solutions.len())? {
        let mut frame = Frame::default();
        for (var, value) in frame.values[..case.width()].iter_mut().enumerate() {
            *value = probe
                .value(u32::try_from(var)?, at, &mut Unmetered)?
                .ok_or("unbound value")?;
        }
        let mut leaves: [&[Row]; 3] = [&[]; 3];
        for (slot, index) in indexes.iter().enumerate() {
            let note = probe
                .fact(slot, at, &mut Unmetered)?
                .ok_or("missing occurrence")?;
            let start = usize::try_from(offsets[slot][usize::try_from(note)?])?;
            let rows = &index.rows[start..];
            let len = rows.partition_point(|r| r.pair == rows[0].pair);
            leaves[slot] = &rows[..len];
        }
        expand(&leaves[..indexes.len()], frame, reading, out);
    }
    Ok(())
}
