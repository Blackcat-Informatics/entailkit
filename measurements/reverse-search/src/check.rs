// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Each exclusion must establish a sufficient reason on the admitted
//! source. A failed observation can also be checked by full replay.

use super::{DOMAIN, Fault, HEADER, Ledger, Request, SIZE};

struct Source {
    mechanism: usize,
    file: u8,
    assumptions: u8,
    strict: bool,
}

impl Source {
    fn permitted(&self, request: Request) -> bool {
        let h = self.assumptions;
        let constraint = if request.shape & 2 == 0 {
            0
        } else {
            [4, 1, 2, 8][self.mechanism]
        };
        self.file == [0, 1, 2, 1][self.mechanism]
            && (request.shape & 1 != 0 || self.file != 1)
            && (request.shape & 4 != 0 || h < 8)
            && h & constraint == constraint
            && h & request.required == request.required
            && (h & 1 == 0 || h & 8 == 0)
            && (h & 2 == 0 || h & 4 != 0)
    }

    fn selected(&self, request: Request) -> bool {
        request.audit.is_none_or(|known| known == self.file)
    }

    fn emits_pass(&self, request: Request) -> bool {
        let h = self.assumptions;
        let authorized = h & 1 != 0 || h & 8 != 0 || (h & 2 != 0 && h & 4 != 0);
        let direct = self.file != 2;
        let adverse = self.file == 1;
        let counts = direct || !self.strict || h & 16 != 0;
        authorized && counts && !(request.clear && adverse)
    }

    // A strict reading of an unverified copy, or a disputed source
    // under clear, cannot emit the requested positive observation.
    // No converse, and no inference from the absence of opposition
    // in the projected view, is licensed here.
    fn excluded_by_law(&self, request: Request) -> bool {
        (self.file == 2 && self.strict && self.assumptions & 16 == 0)
            || (self.file == 1 && request.clear)
    }

    fn matches(&self, request: Request) -> bool {
        self.permitted(request) && self.selected(request) && self.emits_pass(request)
    }
}

pub(super) fn verify(
    request: Request,
    data: &[u8],
    ledger: &mut Ledger,
) -> Result<[u8; DOMAIN / 8], Fault> {
    ledger.pay(3, 1)?;
    if data.len() != SIZE {
        return Err(Fault::Size);
    }
    if !data.starts_with(b"EX01") || data[4..HEADER] != request.binding() {
        return Err(Fault::Binding);
    }
    let mut accepted = [0_u8; DOMAIN / 8];
    let mut reasons = data[HEADER..].iter().copied().enumerate();
    for mechanism in 0..4 {
        for file in 0..3 {
            for assumptions in 0..32 {
                for strict in [false, true] {
                    let s = Source {
                        mechanism,
                        file,
                        assumptions,
                        strict,
                    };
                    let (i, code) = reasons.next().ok_or(Fault::Size)?;
                    // Charge according to the obligation that must be
                    // established, even when short-circuiting saves work.
                    let (column, cost) = match code {
                        b'C' => (4, 1),
                        b'L' => (4, 2),
                        b'I' => (4, 3),
                        _ => (3, 6),
                    };
                    ledger.pay(column, cost)?;
                    match code {
                        b'+' if s.matches(request) => accepted[i / 8] |= 1 << (i % 8),
                        b'-' if !s.matches(request) => (),
                        b'L' if request.enabled & 1 != 0 && s.excluded_by_law(request) => (),
                        b'I' if request.enabled & 2 != 0 && !s.permitted(request) => (),
                        b'C' if request.enabled & 4 != 0 && !s.selected(request) => (),
                        b'?' => return Err(Fault::Incomplete(i)),
                        _ => return Err(Fault::Unsupported(i)),
                    }
                }
            }
        }
    }
    Ok(accepted)
}
