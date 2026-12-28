// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Check a complete inverse image independently of the producer.
//! Each position in a total certificate names one disposition.

mod check;
mod project;
mod search;

#[derive(Default)]
struct Ledger {
    left: u32,
    charges: [u32; 6],
}

impl Ledger {
    fn pay(&mut self, column: usize, cost: u32) -> Result<(), Fault> {
        self.left = self.left.checked_sub(cost).ok_or(Fault::Stopped)?;
        self.charges[column] += cost;
        Ok(())
    }
}

use std::io::{self, Read, Write};

const DOMAIN: usize = 4 * 3 * 32 * 2;
const BINDING: usize = 8;
const HEADER: usize = 4 + BINDING;
const SIZE: usize = HEADER + DOMAIN;

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Request,
    Binding,
    Size,
    Unsupported(usize),
    Incomplete(usize),
    Projection,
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
    required: u8,
    audit: Option<u8>,
    enabled: u8,
}

impl Request {
    fn read(args: &[String]) -> Result<Self, Fault> {
        let [policy, family, condition, audit, enabled] = args else {
            return Err(Fault::Request);
        };
        let clear = match policy.as_str() {
            "support" => false,
            "clear" => true,
            _ => return Err(Fault::Request),
        };
        let shape: u8 = family.parse().map_err(|_shape| Fault::Request)?;
        let required: u8 = condition.parse().map_err(|_condition| Fault::Request)?;
        let enabled: u8 = enabled.parse().map_err(|_enabled| Fault::Request)?;
        if shape >= 16
            || enabled >= 8
            || (required != 0 && (shape & 8 == 0 || !matches!(required, 1 | 2 | 4)))
        {
            return Err(Fault::Request);
        }
        // The trusted input names an audit record independently of
        // any complement in the certificate.
        let audit = match audit.as_str() {
            "none" => None,
            "P" => Some(0),
            "PN" => Some(1),
            "C" => Some(2),
            _ => return Err(Fault::Request),
        };
        Ok(Self {
            clear,
            shape,
            required,
            audit,
            enabled,
        })
    }

    fn binding(self) -> [u8; BINDING] {
        let (record, file) = self.audit.map_or((0, 255), |file| (file + 1, file));
        // Edition, cargo context, observation cutoff, policy, family,
        // condition, audit identity and delivered file tag.
        [
            1,
            1,
            14,
            u8::from(self.clear),
            self.shape,
            self.required,
            record,
            file,
        ]
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    #[expect(
        clippy::disallowed_methods,
        reason = "the standalone checker owns its result pipe"
    )]
    let mut out = io::stdout().lock();
    if args == ["projection"] {
        project::check()?;
        writeln!(out, "six sources, three preimages per view")?;
    } else if let [mode, tail @ ..] = args.as_slice()
        && mode == "batch"
    {
        search::run(tail, &mut out)?;
    } else {
        let request = Request::read(&args)?;
        let mut data = Vec::new();
        io::stdin()
            .lock()
            .take((SIZE + 1) as u64)
            .read_to_end(&mut data)?;
        let mut ledger = Ledger {
            left: 8192,
            ..Ledger::default()
        };
        let accepted = check::verify(request, &data, &mut ledger)?;
        out.write_all(&accepted)?;
    }
    out.flush()?;
    Ok(())
}
