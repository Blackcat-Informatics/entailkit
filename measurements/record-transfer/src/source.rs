// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The admitted public request and typed source records. No held source
//! identifier, rank or date is an input to a request.

use super::Fault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Domain {
    Pair,
    Pressure,
    Population,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct View {
    pub domain: Domain,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pair(u32, u8);

impl Pair {
    fn get(self) -> View {
        View {
            domain: Domain::Pair,
            x: self.0,
            y: 0,
        }
    }

    fn put(self, x: u32) -> Self {
        Self(x, self.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Component {
    code: &'static str,
    label: &'static str,
    magnitude: u32,
    unit: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reading {
    items: [Component; 2],
    frame: (&'static str, &'static str),
    origin: (&'static str, u8),
}

impl Reading {
    fn prior(device: u8, reverse: bool) -> Self {
        let mut items = [
            Component {
                code: "at0004",
                label: "Systolic",
                magnitude: 120,
                unit: "mm[Hg]",
            },
            Component {
                code: "at0005",
                label: "Diastolic",
                magnitude: 80,
                unit: "mm[Hg]",
            },
        ];
        if reverse {
            items.reverse();
        }
        Self {
            items,
            frame: (
                "openEHR-EHR-OBSERVATION.blood_pressure.v2",
                if device < 2 { "sitting" } else { "standing" },
            ),
            origin: ("clinic", device),
        }
    }

    fn get(self) -> View {
        let i = usize::from(self.items[0].code != "at0004");
        View {
            domain: Domain::Pressure,
            x: self.items[i].magnitude,
            y: self.items[1 - i].magnitude,
        }
    }

    fn put(mut self, edit: View) -> Self {
        for c in &mut self.items {
            c.magnitude = if c.code == "at0004" { edit.x } else { edit.y };
        }
        self
    }
}

#[derive(Clone, Copy)]
pub(super) struct Request {
    pub view: View,
    pub condition: u8,
}

pub(super) const HEADER: usize = 14;

#[derive(Clone, Copy)]
pub(super) struct Candidate {
    pub first: u8,
    pub second: u8,
    pub alternate: bool,
}

impl Request {
    pub(super) fn dimensions(self) -> (u8, u8) {
        match self.view.domain {
            Domain::Pair => (3, 1),
            Domain::Pressure => (2, 4),
            Domain::Population => (3, 8),
        }
    }

    pub(super) fn size(self) -> u8 {
        let (a, b) = self.dimensions();
        2 * a * b
    }

    pub(super) fn candidate(self, id: u8) -> Candidate {
        let (a, b) = self.dimensions();
        Candidate {
            first: id / b % a,
            second: id % b,
            alternate: id >= a * b,
        }
    }

    pub(super) fn binding(self) -> [u8; HEADER] {
        let [x0, x1, x2, x3] = self.view.x.to_le_bytes();
        let [y0, y1, y2, y3] = self.view.y.to_le_bytes();
        let (field, value) = match (self.view.domain, self.condition) {
            (_, 0) => (0, 255),
            (Domain::Pressure, 3) => (2, 3),
            (_, n) => (1, n - 1),
        };
        [
            1,
            1,
            self.view.domain as u8,
            x0,
            x1,
            x2,
            x3,
            y0,
            y1,
            y2,
            y3,
            self.condition,
            field,
            value,
        ]
    }

    pub(super) fn matches(self, s: Candidate) -> bool {
        let h = self.binding();
        match h[12] {
            0 => true,
            1 => s.first == h[13],
            _ => s.second == h[13],
        }
    }

    pub(super) fn valid(self, s: Candidate) -> bool {
        self.view.domain != Domain::Pressure || s.second > 1 || s.first == s.second
    }

    pub(super) fn forward(self, id: u8) -> bool {
        let s = self.candidate(id);
        let mut edit = self.view;
        if s.alternate {
            edit.x += 1;
        }
        let projection = match self.view.domain {
            Domain::Pair => Pair(0, s.first).put(edit.x).get(),
            Domain::Pressure => {
                if matches!((s.first, s.second), (0, 1) | (1, 0)) {
                    return false;
                }
                Reading::prior(s.second, s.first == 1).put(edit).get()
            }
            Domain::Population => {
                let statement = (edit.x, s.first, 2018 + u16::from(s.second));
                View {
                    domain: Domain::Population,
                    x: statement.0,
                    y: 0,
                }
            }
        };
        let admitted = match (self.view.domain, self.condition) {
            (_, 0) => true,
            (Domain::Pressure, 3) => s.second == 3,
            (_, c) => s.first + 1 == c,
        };
        admitted && projection == self.view
    }

    pub(super) fn check_binding(self, received: &[u8]) -> Result<(), Fault> {
        if received != self.binding() {
            return Err(Fault::Binding);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updating_the_view_keeps_a_prior_but_cannot_identify_it() {
        let old = Pair(1, 2);
        let other = Pair(1, 0);
        assert_eq!(old.get(), other.get());
        assert_eq!(old.put(old.get().x), old);
        assert_eq!(old.put(0).get().x, 0);
        assert_eq!(old.put(0).put(1), old.put(1));
        assert_ne!(other.put(old.get().x), old);
    }

    #[test]
    fn edits_keep_the_original_component_context_and_provenance() {
        let prior = Reading::prior(3, true);
        let edit = View {
            domain: Domain::Pressure,
            x: 124,
            y: 82,
        };
        let next = View { x: 120, ..edit };
        let updated = prior.put(edit);
        assert_eq!(prior.put(prior.get()), prior);
        assert_eq!(updated.get(), edit);
        assert_eq!(updated.put(next), prior.put(next));
        assert_eq!(updated.put(prior.get()), prior);
        assert_eq!(updated.items[0].magnitude, 82);
        assert_eq!(updated.items[1].magnitude, 124);
    }
}
