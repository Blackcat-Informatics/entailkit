// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The validator beside that of PurRDF. The README gives the manifest with
//! which this program builds outside the repository.

mod cases;
mod convert;
mod corpus;

use std::io::Write as _;
use std::path::Path;

use entailkit_core::Amounts;
use entailkit_session::{Cancellation, Ledger};
use thin_rust_alloc_probe::CountingAllocator;

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

fn unbounded() -> Ledger {
    Ledger::new(u64::MAX, Amounts::UNBOUNDED, &Cancellation::new())
}

#[expect(
    clippy::disallowed_methods,
    reason = "the measurement binary owns its output stream"
)]
fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let lines = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["cases"] => cases::run()?,
        ["corpus", path] => corpus::run(Path::new(path))?,
        _ => return Err("usage: shex-qualification cases | corpus PATH".to_owned()),
    };
    let written = std::io::stdout().write_all(lines.as_bytes());
    written.map_err(|error| error.to_string())
}
