// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Inspect a finite family under a common proof and budget contract.

mod check;
mod encode;

use check::Inventory;
use std::io::{self, Read, Write};

const DOMAIN: usize = 1024;
const BITS: usize = 6;
const QUESTIONS: u8 = 8;
const HEADER: usize = 10;
type Rows = [u8; DOMAIN];

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Request,
    Binding,
    Format,
    Dependency,
    Extra,
    Missing,
    Local,
    Witness,
    Stopped,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Fault {}

#[derive(Clone, Copy)]
struct Request {
    clear: bool,
    shape: u8,
    condition: u8,
    method: u8,
}

impl Request {
    fn read(args: &[String]) -> Result<Self, Fault> {
        let [policy, family, condition, method] = args else {
            return Err(Fault::Request);
        };
        let shape = family.parse().map_err(|_shape| Fault::Request)?;
        let condition = condition.parse().map_err(|_mask| Fault::Request)?;
        if shape >= 16 || (condition != 0 && (shape & 8 == 0 || !matches!(condition, 1..=4 | 16))) {
            return Err(Fault::Request);
        }
        Ok(Self {
            clear: match policy.as_str() {
                "support" => false,
                "clear" => true,
                _ => return Err(Fault::Request),
            },
            shape,
            condition,
            method: match method.as_str() {
                "replay" => 0,
                "standpoint" => 1,
                "diagram" => 2,
                _ => return Err(Fault::Request),
            },
        })
    }

    fn binding(self) -> [u8; HEADER - 2] {
        // Edition, cargo, message time and path, policy, shape, condition, method.
        [
            1,
            1,
            14,
            0,
            u8::from(self.clear),
            self.shape,
            self.condition,
            self.method,
        ]
    }
}

#[derive(Clone, Copy)]
enum Charge {
    Prepare,
    Search(u32),
    Log(u32),
    Check(u32),
    Deliver,
}

#[derive(Default)]
struct Ledger {
    charges: [u32; 5],
    left: u32,
}

impl Ledger {
    fn pay(&mut self, charge: Charge) -> Result<(), Fault> {
        let (column, units) = match charge {
            Charge::Prepare => (0, 1),
            Charge::Search(steps) => (1, steps),
            Charge::Log(bytes) => (2, bytes),
            Charge::Check(steps) => (3, steps),
            Charge::Deliver => (4, 1),
        };
        self.left = self.left.checked_sub(units).ok_or(Fault::Stopped)?;
        self.charges[column] += units;
        Ok(())
    }
}

fn collect(
    request: Request,
    shared: bool,
    ledger: &mut Ledger,
    out: &mut Vec<u8>,
) -> Result<(), Fault> {
    for first in (0..QUESTIONS).step_by(if shared { usize::from(QUESTIONS) } else { 1 }) {
        let proof = encode::make(request, ledger)?;
        let family = check::verify(request, &proof, Inventory::Full, ledger)?;
        let end = if shared { QUESTIONS } else { first + 1 };
        for q in first..end {
            let result = family.answer(q, ledger)?;
            ledger.pay(Charge::Deliver)?;
            if q == first {
                out.extend_from_slice(&u16::try_from(proof.len())?.to_le_bytes());
                out.extend_from_slice(&proof);
            }
            out.extend_from_slice(&result.to_le_bytes());
        }
    }
    Ok(())
}

impl From<std::num::TryFromIntError> for Fault {
    fn from(_: std::num::TryFromIntError) -> Self {
        Self::Format
    }
}

fn batch(mut request: Request, shared: bool, ceiling: u32) -> Result<Vec<u8>, Fault> {
    let mut ledger = Ledger {
        left: ceiling,
        ..Ledger::default()
    };
    ledger.pay(Charge::Deliver)?;
    let mut data = vec![0; 24];
    for condition in [0, 1, 2, 4, 3] {
        if condition != 0 && request.shape & 8 == 0 {
            break;
        }
        request.condition = condition;
        match collect(request, shared, &mut ledger, &mut data) {
            Ok(()) => (),
            Err(Fault::Stopped) => break,
            Err(fault) => return Err(fault),
        }
    }
    for (dest, charge) in data
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(ledger.charges.into_iter().chain([ledger.left]))
    {
        dest.copy_from_slice(&charge.to_le_bytes());
    }
    Ok(data)
}

fn run(args: &[String], out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let start = std::time::Instant::now();
    let [policy, shape, method, mode, limit, repeats] = args else {
        return Err(Fault::Request.into());
    };
    let request = Request::read(&[policy.clone(), shape.clone(), "0".into(), method.clone()])?;
    let shared = match mode.as_str() {
        "shared" => true,
        "separate" => false,
        _ => return Err(Fault::Request.into()),
    };
    let ceiling: u32 = limit.parse()?;
    let count: u8 = repeats.parse()?;
    if ceiling == 0 || count > 16 {
        return Err(Fault::Request.into());
    }
    let mut first = None;
    for _ in 0..count {
        let data = batch(std::hint::black_box(request), shared, ceiling)?;
        if first.as_ref().is_some_and(|prev| prev != &data) {
            return Err(Fault::Binding.into());
        }
        first = Some(data);
    }
    if let Some(data) = first {
        out.write_all(&data)?;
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
            reason = "the measurement host reads the counters on a separate pipe"
        )]
        let mut log = io::stderr().lock();
        writeln!(log, "{ns} {}", peak * 1024)?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    #[expect(
        clippy::disallowed_methods,
        reason = "the checker owns its result pipe"
    )]
    let mut out = io::stdout().lock();
    if let [mode, tail @ ..] = args.as_slice()
        && mode == "batch"
    {
        return run(tail, &mut out);
    }
    let [claim, tail @ ..] = args.as_slice() else {
        return Err(Fault::Request.into());
    };
    let inventory = match claim.as_str() {
        "full" => Inventory::Full,
        "page" => Inventory::Page,
        "assertion" => Inventory::Assertion,
        "truncated" => Inventory::Truncated,
        _ => return Err(Fault::Request.into()),
    };
    let request = Request::read(tail)?;
    let mut proof = Vec::new();
    io::stdin().lock().take(65536).read_to_end(&mut proof)?;
    let mut ledger = Ledger {
        left: 1 << 20,
        ..Ledger::default()
    };
    let family = check::verify(request, &proof, inventory, &mut ledger)?;
    for q in 0..QUESTIONS {
        out.write_all(&family.answer(q, &mut ledger)?.to_le_bytes())?;
    }
    out.flush()?;
    Ok(())
}
