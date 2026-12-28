// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Bounded investigations over restrictions of the inspection example.
//! A complete request yields a frame of witnesses and checked answers.
//! An interrupted request contributes cost and no frame.

mod search;

use super::{Fault, Question, ROWS, WIDTH, answers, verify};
use search::{Method, Store};
use std::fmt::Write as _;
use std::io::{self, Read, Write};

#[derive(Clone, Copy)]
enum Work {
    Prepare,
    Search,
    Log,
    Check,
    Deliver,
}

#[derive(Default)]
struct Ledger {
    left: u32,
    spent: [u32; 5],
    proposed: u32,
    verified: u32,
}

impl Ledger {
    fn append(&mut self, rows: u32) -> Result<(), Fault> {
        self.pay(Work::Log, rows)?;
        self.proposed += rows;
        Ok(())
    }

    fn pay(&mut self, kind: Work, amount: u32) -> Result<(), Fault> {
        self.left = self.left.checked_sub(amount).ok_or(Fault::Stopped)?;
        self.spent[kind as usize] += amount;
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Source<'a> {
    Local(Method, bool),
    Imported(&'a [u8]),
}

impl Source<'_> {
    fn request(
        &mut self,
        question: Question,
        store: &mut Store,
        ledger: &mut Ledger,
    ) -> Result<Vec<u8>, Fault> {
        match self {
            Self::Local(method, share) => {
                if !*share {
                    *store = Store::default();
                }
                store.propose(question, *method, ledger)
            }
            Self::Imported(input) => {
                let (size, body) = input.split_first_chunk::<2>().ok_or(Fault::Malformed)?;
                let length = usize::from(u16::from_le_bytes(*size));
                if length > super::HEADER + ROWS * WIDTH {
                    return Err(Fault::Malformed);
                }
                let (packet, rest) = body.split_at_checked(length).ok_or(Fault::Malformed)?;
                *input = rest;
                ledger.pay(Work::Log, 1)?;
                ledger.append(u32::try_from(length / WIDTH).map_err(|_error| Fault::Malformed)?)?;
                Ok(packet.to_vec())
            }
        }
    }
}

fn inspect(
    question: Question,
    explain: bool,
    packet: &[u8],
    ledger: &mut Ledger,
) -> Result<Vec<u8>, Fault> {
    // Cover every assignment once, including the proposed memberships.
    // The proof scan and the classification are separate charges.
    let rows = packet.len().saturating_sub(super::HEADER) / WIDTH;
    let scan = u32::try_from(ROWS + rows).map_err(|_error| Fault::Malformed)?;
    ledger.pay(Work::Check, scan)?;
    let checked = verify(packet, question)?;
    ledger.verified = ledger.proposed;
    let mut lines = Vec::new();
    if explain {
        ledger.pay(Work::Check, 24 * 32)?;
        answers(&checked, &mut lines).map_err(|_error| Fault::Malformed)?;
        ledger.pay(Work::Deliver, 24)?;
    } else {
        ledger.pay(Work::Check, 12)?;
        let mut files = 0_u8;
        for (pair, bits) in checked.0.as_chunks::<64>().0.iter().enumerate() {
            if bits.contains(&true) {
                files |= 1 << (pair % 3);
            }
        }
        ledger.pay(Work::Deliver, 1)?;
        lines.push(files);
    }
    Ok(lines)
}

fn investigate(
    clear: bool,
    shape: u8,
    mut source: Source<'_>,
    ceiling: u32,
) -> Result<Vec<u8>, Fault> {
    let mut ledger = Ledger {
        left: ceiling,
        ..Ledger::default()
    };
    // Reserve the status report and charge the finite exclusion tests.
    ledger.pay(Work::Deliver, 1)?;
    ledger.pay(Work::Prepare, 65)?;
    super::check_exclusions()?;
    let mut store = Store::default();
    let mut output = Vec::new();
    let total = if shape & 8 == 0 { 2 } else { 8 };
    for i in 0..total {
        if ledger.left == 0 {
            break;
        }
        ledger.pay(Work::Prepare, 1)?;
        let question = Question {
            clear,
            shape,
            required: [0, 1, 2, 4][i / 2],
        };
        let attempt = source
            .request(question, &mut store, &mut ledger)
            .and_then(|packet| {
                let lines = inspect(question, i % 2 == 0, &packet, &mut ledger)?;
                Ok((packet, lines))
            });
        match attempt {
            Ok((packet, lines)) => {
                for part in [packet, lines] {
                    let length = u16::try_from(part.len()).map_err(|_error| Fault::Malformed)?;
                    output.extend_from_slice(&length.to_le_bytes());
                    output.extend_from_slice(&part);
                }
            }
            Err(Fault::Stopped) if matches!(source, Source::Local(..)) => break,
            Err(error) => return Err(error),
        }
    }
    if matches!(source, Source::Imported(rest) if !rest.is_empty()) {
        return Err(Fault::Malformed);
    }
    let mut summary = String::new();
    for count in ledger.spent {
        write!(summary, "{count} ").map_err(|_error| Fault::Malformed)?;
    }
    writeln!(
        summary,
        "{} {} {}",
        ledger.left, ledger.proposed, ledger.verified
    )
    .map_err(|_error| Fault::Malformed)?;
    let mut result = summary.into_bytes();
    result.extend(output);
    Ok(result)
}

pub(super) fn run(
    clear: bool,
    args: &[String],
    out: &mut impl Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let started = std::time::Instant::now();
    let [name, mode, shape, ceiling, repeats] = args else {
        return Err(Fault::Header.into());
    };
    let shape: u8 = shape.parse()?;
    let ceiling: u32 = ceiling.parse()?;
    let repeats: u8 = repeats.parse()?;
    if shape >= 16 || ceiling < 128 || repeats > 64 {
        return Err(Fault::Header.into());
    }
    let mut data = Vec::new();
    // Imported proposals have a single contract. Validate every frame
    // at the fixed cap. Only local producers have a load or a stop run.
    let source = if name == "import" && mode == "separate" && ceiling == 16_384 && repeats == 1 {
        let max = 8 * (2 + super::HEADER + ROWS * WIDTH);
        io::stdin()
            .lock()
            .take((max + 1) as u64)
            .read_to_end(&mut data)?;
        Source::Imported(&data)
    } else {
        let method = match name.as_str() {
            "filter" => Method::Filter,
            "labels" => Method::Labels,
            "diagram" => Method::Diagram,
            _ => return Err(Fault::Header.into()),
        };
        let reuse = match mode.as_str() {
            "shared" => true,
            "separate" => false,
            _ => return Err(Fault::Header.into()),
        };
        Source::Local(method, reuse)
    };
    let mut last = None;
    for _ in 0..repeats {
        let result = investigate(clear, shape, std::hint::black_box(source), ceiling)?;
        if last.as_ref().is_some_and(|expected| *expected != result) {
            return Err(Fault::Malformed.into());
        }
        last = Some(result);
    }
    if let Some(result) = last {
        out.write_all(&result)?;
    }
    out.flush()?;
    if repeats != 1 {
        // Only the native measurement command reads Linux telemetry.
        let elapsed = started.elapsed().as_nanos();
        let status = std::fs::read_to_string("/proc/self/status")?;
        let peak: u64 = status
            .lines()
            .find_map(|line| line.strip_prefix("VmHWM:"))
            .and_then(|value| value.strip_suffix(" kB"))
            .ok_or(Fault::Header)?
            .trim()
            .parse()?;
        #[expect(
            clippy::disallowed_methods,
            reason = "the pilot sends telemetry separately from evidence"
        )]
        let mut log = io::stderr().lock();
        writeln!(log, "{elapsed} {}", peak * 1024)?;
    }
    Ok(())
}
