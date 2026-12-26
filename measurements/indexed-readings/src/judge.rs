// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The judgment of a formula in a reading and over a family, under a
//! policy, from the marks an arm reads of the least valuation. The README
//! states each policy and why the least valuation decides it.

use std::collections::BTreeSet;

use crate::arms::Arm;
use crate::formula::{Algebra, Formula, Marks};
use crate::source::{Atom, Theory};
use crate::stated::Probe;

/// The admissible valuations of a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Valuations {
    /// The least closed valuation alone.
    Least,
    /// Every closed valuation.
    Fde,
    /// Every closed valuation with no glut in the reading.
    K3,
    /// Every closed valuation with no gap in the reading.
    Lp,
    /// Every closed valuation with neither in the reading.
    Classical,
}

/// The three parts of a policy.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Policy {
    pub(crate) name: &'static str,
    pub(crate) valuations: Valuations,
    pub(crate) algebra: Algebra,
    /// Whether a designated value has no opposition.
    pub(crate) exact: bool,
}

/// The policies, by name.
pub(crate) const POLICIES: [Policy; 8] = [
    policy("least", Valuations::Least, Algebra::Strong, false),
    policy("least-t", Valuations::Least, Algebra::Strong, true),
    policy("fde", Valuations::Fde, Algebra::Strong, false),
    policy("fde-t", Valuations::Fde, Algebra::Strong, true),
    policy("k3", Valuations::K3, Algebra::Strong, false),
    policy("k3-weak", Valuations::K3, Algebra::Weak, false),
    policy("lp", Valuations::Lp, Algebra::Strong, false),
    policy("classical", Valuations::Classical, Algebra::Strong, false),
];

/// One policy.
const fn policy(
    name: &'static str,
    valuations: Valuations,
    algebra: Algebra,
    exact: bool,
) -> Policy {
    Policy {
        name,
        valuations,
        algebra,
        exact,
    }
}

impl Policy {
    /// Whether a value is designated.
    const fn designates(self, value: Marks) -> bool {
        value.0 && !(self.exact && value.1)
    }

    /// Whether a judgment needs to know that the reading has no glut.
    const fn excludes_gluts(self) -> bool {
        matches!(self.valuations, Valuations::K3 | Valuations::Classical)
    }

    /// Whether a judgment needs to know that the reading has no gap.
    const fn excludes_gaps(self) -> bool {
        matches!(self.valuations, Valuations::Lp | Valuations::Classical)
    }

    /// Whether every closed valuation is admissible and a designated
    /// value has no opposition. The valuation that gives every atom both
    /// marks is closed, so no formula is then supported or opposed.
    const fn settles_nothing(self) -> bool {
        matches!(self.valuations, Valuations::Fde) && self.exact
    }
}

/// An unsound shortcut that a control arm takes in place of the policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shortcut {
    /// None: the policy as stated.
    None,
    /// A reading with a glut supports and opposes every formula.
    Explode,
    /// A family is judged from marks gathered atom by atom over its
    /// members, so two occurrences of an atom are read in two readings.
    Decorrelate,
}

/// Yes, no or unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tri {
    Yes,
    No,
    Unknown,
}

impl Tri {
    /// The word of the value.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Unknown => "unknown",
        }
    }

    /// Yes or no.
    const fn of(holds: bool) -> Self {
        if holds { Self::Yes } else { Self::No }
    }

    /// Yes when the mark is in the least valuation, and unknown otherwise.
    const fn at_least(holds: bool) -> Self {
        if holds { Self::Yes } else { Self::Unknown }
    }

    /// The negation.
    const fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Unknown => Self::Unknown,
        }
    }

    /// Whether every value is yes. One no decides it.
    fn all(values: impl Iterator<Item = Self>) -> Self {
        let mut whole = Self::Yes;
        for value in values {
            match value {
                Self::No => return Self::No,
                Self::Unknown => whole = Self::Unknown,
                Self::Yes => {}
            }
        }
        whole
    }
}

/// The judgment of a formula in a reading.
#[derive(Debug, Clone)]
pub(crate) struct Judged {
    pub(crate) status: &'static str,
    /// Support and opposition, where the status has them.
    pub(crate) sides: Option<(Tri, Tri)>,
    /// Whether the reading is known to have an admissible valuation or
    /// known to have none. An unfinished attempt can leave it open.
    pub(crate) valued: bool,
    /// The source of each claim the judgment rests on.
    pub(crate) depends: BTreeSet<String>,
}

impl Judged {
    /// A judgment with both sides.
    fn sides(support: Tri, opposition: Tri, depends: BTreeSet<String>) -> Self {
        let status = match (support, opposition) {
            (Tri::Yes, Tri::No) => "supported",
            (Tri::No, Tri::Yes) => "opposed",
            (Tri::Yes, Tri::Yes) => "both",
            (Tri::No, Tri::No) => "neither",
            _ => "undetermined",
        };
        Self {
            status,
            sides: Some((support, opposition)),
            valued: true,
            depends,
        }
    }

    /// A judgment that an unfinished attempt leaves open, with whether
    /// the reading is known to have an admissible valuation.
    fn open(valued: bool) -> Self {
        Self {
            valued,
            ..Self::sides(Tri::Unknown, Tri::Unknown, BTreeSet::new())
        }
    }
}

/// The universal judgments of a formula over a family.
#[derive(Debug, Clone)]
pub(crate) struct Universal {
    pub(crate) status: &'static str,
    /// Universal support and opposition, then the uncontested two.
    pub(crate) holds: Option<[Tri; 4]>,
    pub(crate) depends: BTreeSet<String>,
}

/// The readings a theory requests a judgment in.
fn asked(theory: &Theory) -> BTreeSet<usize> {
    let members = theory
        .everys
        .iter()
        .filter_map(|every| theory.families.get(every.place))
        .flat_map(|family| family.members.iter().copied());
    theory
        .asks
        .iter()
        .map(|ask| ask.place)
        .chain(members)
        .collect()
}

/// Everything a policy reads of the least valuation for the requests of a
/// theory.
pub(crate) fn needs(theory: &Theory, policy: Policy, shortcut: Shortcut) -> BTreeSet<Probe> {
    let mut probes = BTreeSet::new();
    if policy.settles_nothing() {
        return probes;
    }
    for ask in &theory.asks {
        for atom in ask.formula.atoms() {
            probes.insert(Probe::Marks(ask.place, atom.clone()));
        }
    }
    for every in &theory.everys {
        let members = theory
            .families
            .get(every.place)
            .map(|family| &family.members);
        for &member in members.into_iter().flatten() {
            for atom in every.formula.atoms() {
                probes.insert(Probe::Marks(member, atom.clone()));
            }
        }
    }
    let ground = theory.ground();
    for reading in asked(theory) {
        if policy.excludes_gluts() || shortcut == Shortcut::Explode {
            probes.insert(Probe::Glut(reading));
        }
        if policy.excludes_gaps() {
            for atom in &ground {
                probes.insert(Probe::Marks(reading, atom.clone()));
            }
        }
    }
    probes
}

/// Whether no ground atom of a reading is a gap in the least valuation,
/// or none when an attempt stopped.
fn total(
    arm: &mut dyn Arm,
    theory: &Theory,
    reading: usize,
    after: bool,
) -> Result<Option<bool>, String> {
    let mut total = true;
    for atom in theory.ground() {
        match arm.probe(&Probe::Marks(reading, atom), after)?.marks {
            None => return Ok(None),
            Some(marks) => total &= marks != (false, false),
        }
    }
    Ok(Some(total))
}

/// Judges a formula in a reading.
pub(crate) fn reading(
    arm: &mut dyn Arm,
    theory: &Theory,
    policy: Policy,
    shortcut: Shortcut,
    place: usize,
    formula: &Formula,
    after: bool,
) -> Result<Judged, String> {
    if policy.settles_nothing() {
        return Ok(Judged::sides(Tri::No, Tri::No, BTreeSet::new()));
    }
    if policy.excludes_gluts() || shortcut == Shortcut::Explode {
        let glut = arm.probe(&Probe::Glut(place), after)?;
        match glut.marks {
            None => return Ok(Judged::open(false)),
            Some((true, _)) if shortcut == Shortcut::Explode => {
                return Ok(Judged::sides(Tri::Yes, Tri::Yes, glut.depends));
            }
            Some((true, _)) => {
                return Ok(Judged {
                    status: "no-valuation",
                    sides: None,
                    valued: true,
                    depends: glut.depends,
                });
            }
            Some((false, _)) => {}
        }
    }
    let mut depends = BTreeSet::new();
    let mut known: Vec<(&Atom, Marks)> = Vec::new();
    for atom in formula.atoms() {
        let found = arm.probe(&Probe::Marks(place, atom.clone()), after)?;
        let Some(marks) = found.marks else {
            return Ok(Judged::open(policy.valuations != Valuations::Classical));
        };
        known.push((atom, marks));
        depends.extend(found.depends);
    }
    let marks = |atom: &Atom| {
        known
            .iter()
            .find(|(held, _)| *held == atom)
            .map_or((false, false), |&(_, marks)| marks)
    };
    let value = formula.value(policy.algebra, &marks);
    let support = policy.designates(value);
    let opposition = policy.designates((value.1, value.0));
    // The least valuation is the least admissible one when it is
    // admissible itself. It always is under `least`, `fde` and, with no
    // glut in the reading, `k3`. Under `lp` and `classical` it is when no
    // atom of the reading is a gap.
    let decides = if policy.excludes_gaps() {
        total(arm, theory, place, after)?
    } else {
        Some(true)
    };
    Ok(match (decides, policy.valuations) {
        (Some(true), _) => Judged::sides(Tri::of(support), Tri::of(opposition), depends),
        // A mark of the least valuation is in every admissible one. With
        // gaps, the valuations without a gap can agree on more.
        (_, Valuations::Lp) => {
            Judged::sides(Tri::at_least(support), Tri::at_least(opposition), depends)
        }
        // With gaps, the reading may have no valuation at all.
        _ => Judged::open(false),
    })
}

/// Judges a formula over a family.
pub(crate) fn family(
    arm: &mut dyn Arm,
    theory: &Theory,
    policy: Policy,
    shortcut: Shortcut,
    members: &[usize],
    formula: &Formula,
    after: bool,
) -> Result<Universal, String> {
    let none = |status| Universal {
        status,
        holds: None,
        depends: BTreeSet::new(),
    };
    if members.is_empty() {
        return Ok(none("empty-family"));
    }
    if shortcut == Shortcut::Decorrelate && !policy.settles_nothing() {
        return gathered(arm, policy, members, formula, after);
    }
    let mut depends = BTreeSet::new();
    let mut sides = Vec::with_capacity(members.len());
    let mut open = false;
    for &member in members {
        let judged = reading(arm, theory, policy, shortcut, member, formula, after)?;
        let Some(pair) = judged.sides else {
            // The family has the status of the member, and rests on what
            // gives the member that status.
            return Ok(Universal {
                status: judged.status,
                holds: None,
                depends: judged.depends,
            });
        };
        open |= !judged.valued;
        sides.push(pair);
        depends.extend(judged.depends);
    }
    if open {
        // A member that may have no valuation leaves every judgment of
        // the family open, whatever the other members decide.
        return Ok(Universal {
            status: "judged",
            holds: Some([Tri::Unknown; 4]),
            depends,
        });
    }
    let support = Tri::all(sides.iter().map(|pair| pair.0));
    let opposition = Tri::all(sides.iter().map(|pair| pair.1));
    let unopposed = Tri::all(sides.iter().map(|pair| pair.1.not()));
    let unsupported = Tri::all(sides.iter().map(|pair| pair.0.not()));
    Ok(Universal {
        status: "judged",
        holds: Some([
            support,
            opposition,
            Tri::all([support, unopposed].into_iter()),
            Tri::all([opposition, unsupported].into_iter()),
        ]),
        depends,
    })
}

/// The shortcut that gathers the marks of each atom over the family and
/// values the formula once.
fn gathered(
    arm: &mut dyn Arm,
    policy: Policy,
    members: &[usize],
    formula: &Formula,
    after: bool,
) -> Result<Universal, String> {
    let mut depends = BTreeSet::new();
    let mut known: Vec<(&Atom, Marks)> = Vec::new();
    for atom in formula.atoms() {
        let mut every = (true, true);
        for &member in members {
            let found = arm.probe(&Probe::Marks(member, atom.clone()), after)?;
            let Some(marks) = found.marks else {
                return Ok(Universal {
                    status: "judged",
                    holds: Some([Tri::Unknown; 4]),
                    depends,
                });
            };
            every = (every.0 && marks.0, every.1 && marks.1);
            depends.extend(found.depends);
        }
        known.push((atom, every));
    }
    let marks = |atom: &Atom| {
        known
            .iter()
            .find(|(held, _)| *held == atom)
            .map_or((false, false), |&(_, marks)| marks)
    };
    let value = formula.value(policy.algebra, &marks);
    let support = policy.designates(value);
    let opposition = policy.designates((value.1, value.0));
    Ok(Universal {
        status: "judged",
        holds: Some([
            Tri::of(support),
            Tri::of(opposition),
            Tri::of(support && !opposition),
            Tri::of(opposition && !support),
        ]),
        depends,
    })
}
