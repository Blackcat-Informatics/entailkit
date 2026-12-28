// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Propose witnesses by replay or by ruling out parts of the product.
//! The caller chooses the enabled pruning rules independently of the
//! supplied audit and the forward observation.

use super::{Fault, HEADER, Ledger, Request, SIZE, check};
use std::io::{self, Write};

fn propose(request: Request, i: usize, ledger: &mut Ledger) -> Result<u8, Fault> {
    let cause = i / 192;
    let file = (i / 64) % 3;
    let mask = (i / 2) % 32;
    let linked = file == 2;
    let disputed = file == 1;
    let matches = request.audit.is_none_or(|tag| usize::from(tag) == file);
    if request.enabled & 4 != 0 && request.audit.is_some() {
        ledger.pay(0, 1)?;
        if !matches {
            return Ok(b'C');
        }
    }
    let invariant = || {
        let admissible = match (cause, file) {
            (0, 0) | (2, 2) => true,
            (1 | 3, 1) => request.shape & 1 != 0,
            _ => false,
        };
        let needs = [4, 1, 2, 8][cause];
        admissible
            && (request.shape & 2 == 0 || mask & needs != 0)
            && (request.shape & 4 != 0 || mask < 8)
            && (mask & usize::from(request.required)) == usize::from(request.required)
            && mask & 9 != 9
            && mask & 6 != 2
    };
    if request.enabled & 2 != 0 {
        ledger.pay(0, 1)?;
        if !invariant() {
            return Ok(b'I');
        }
    }
    if request.enabled & 1 != 0 {
        ledger.pay(0, 1)?;
        if (linked && i % 2 == 1 && mask < 16) || (disputed && request.clear) {
            return Ok(b'L');
        }
    }
    // A surviving candidate always gets a full forward application.
    ledger.pay(1, 1)?;
    let signed = mask & 9 != 0 || mask & 6 == 6;
    let pass = !linked || i.is_multiple_of(2) || mask & 16 != 0;
    let satisfies = pass && signed && (!request.clear || !disputed);
    Ok(if satisfies && matches && invariant() {
        b'+'
    } else {
        b'-'
    })
}

fn issue(request: Request, ledger: &mut Ledger, output: &mut Vec<u8>) -> Result<(), Fault> {
    ledger.pay(2, 1)?;
    let mut proof = [0_u8; SIZE];
    proof[..4].copy_from_slice(b"EX01");
    proof[4..HEADER].copy_from_slice(&request.binding());
    for (i, code) in proof[HEADER..].iter_mut().enumerate() {
        let result = propose(request, i, ledger)?;
        ledger.pay(2, 1)?;
        *code = result;
    }
    let answer = check::verify(request, &proof, ledger)?;
    ledger.pay(5, 1)?;
    output.extend_from_slice(&proof);
    output.extend_from_slice(&answer);
    Ok(())
}

fn batch(mut request: Request, ceiling: u32) -> Result<Vec<u8>, Fault> {
    let mut ledger = Ledger {
        left: ceiling,
        ..Ledger::default()
    };
    ledger.pay(5, 1)?;
    let mut output = Vec::new();
    'requests: for required in [0, 1, 2, 4] {
        if required != 0 && request.shape & 8 == 0 {
            break;
        }
        request.required = required;
        for audit in [None, Some(0), Some(1), Some(2)] {
            request.audit = audit;
            match issue(request, &mut ledger, &mut output) {
                Ok(()) => (),
                Err(Fault::Stopped) => break 'requests,
                Err(fault) => return Err(fault),
            }
        }
    }
    let mut result = Vec::new();
    for word in ledger.charges.into_iter().chain([ledger.left]) {
        result.extend_from_slice(&word.to_le_bytes());
    }
    result.extend(output);
    Ok(result)
}

pub(super) fn run(args: &[String], out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let start = std::time::Instant::now();
    let [policy, shape, enabled, ceiling, repeats] = args else {
        return Err(Fault::Request.into());
    };
    let request = Request::read(&[
        policy.clone(),
        shape.clone(),
        "0".into(),
        "none".into(),
        enabled.clone(),
    ])?;
    let ceiling: u32 = ceiling.parse()?;
    let count: u8 = repeats.parse()?;
    if ceiling == 0 || count > 16 {
        return Err(Fault::Request.into());
    }
    let mut first = None;
    for _ in 0..count {
        let next = batch(std::hint::black_box(request), ceiling)?;
        if first.as_ref().is_some_and(|f| f != &next) {
            return Err(Fault::Binding.into());
        }
        first = Some(next);
    }
    if let Some(result) = first {
        out.write_all(&result)?;
    }
    out.flush()?;
    if count != 1 {
        let ns = start.elapsed().as_nanos();
        let status = std::fs::read_to_string("/proc/self/status")?;
        let peak: u64 = status
            .lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .and_then(|s| s.strip_suffix(" kB"))
            .ok_or(Fault::Request)?
            .trim()
            .parse()?;
        #[expect(
            clippy::disallowed_methods,
            reason = "the measurement host receives counters on a separate pipe"
        )]
        let mut log = io::stderr().lock();
        writeln!(log, "{ns} {}", peak * 1024)?;
    }
    Ok(())
}
