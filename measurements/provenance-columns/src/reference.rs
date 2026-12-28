// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The reference check: every arm on every tiny instance, against a search
//! that tries every assignment, the shipped engine and the kernel.

use entailkit::{Digest, Explanation, Step};

use crate::engine::{Case, explained};
use crate::evaluate::{Arm, State};
use crate::explain::{explanation, form};
use crate::heights::{Heights, exhaustive};
use crate::input::{Atom, Input, atom, closure_laws, layered_laws, stated};
use crate::tally::{Spent, Tally, text};

/// The counts of one family.
#[derive(Debug, Default)]
struct Counts {
    instances: u64,
    /// The explanations the kernel accepts at the reference height and
    /// that have the form of the engine's own.
    explained: u64,
    /// The atoms no arm explains.
    absent: u64,
    /// The damaged explanations refused, by fault.
    refused: [u64; FAULTS.len()],
    /// The explanations of `round` that fail or have another height.
    misled: u64,
}

/// The faults put into explanations.
const FAULTS: [&str; 7] = [
    "cut",
    "rule",
    "constant",
    "premise",
    "claim",
    "level",
    "withdrawn",
];

/// Runs the reference check and returns its report, one line for each
/// family.
pub(crate) fn run() -> Spent<Vec<String>> {
    let mut lines = Vec::new();
    let mut report = |family: &str, counts: &Counts| {
        let refused = FAULTS.iter().zip(counts.refused);
        let refused = refused.map(|(name, number)| format!(" {name}={number}"));
        lines.push(format!(
            "check {family} instances={} explained={} absent={} round_misled={} refused:{}",
            counts.instances,
            counts.explained,
            counts.absent,
            counts.misled,
            refused.collect::<String>(),
        ));
    };
    let mut counts = Counts::default();
    for nodes in 4..8 {
        let misled = counts.misled;
        instance(&Input::layered(nodes), &mut counts)?;
        if counts.misled == misled {
            return Err("round explains the counterexample".to_string());
        }
    }
    report("counterexample", &counts);
    let mut counts = Counts::default();
    instance(&Input::shortcut(), &mut counts)?;
    report("shortcut", &counts);
    let mut counts = Counts::default();
    instance(&Input::cycle(), &mut counts)?;
    report("cycle", &counts);
    let pairs: Vec<[usize; 2]> = (0..9).map(|at| [at / 3, at % 3]).collect();
    let graph = |set: usize| {
        let held = pairs.iter().enumerate();
        let held = held.filter(move |(at, _)| set >> at & 1 == 1);
        held.map(|(_, pair)| atom("edge", *pair))
            .collect::<Vec<Atom>>()
    };
    let mut closure = Counts::default();
    let mut layered = Counts::default();
    for set in 0..512 {
        each_claim(&closure_laws(), &graph(set), &mut closure)?;
        for shortcut in [None].into_iter().chain(pairs.iter().map(Some)) {
            let mut claims = graph(set);
            claims.extend(shortcut.map(|pair| atom("s", *pair)));
            each_claim(&layered_laws(), &claims, &mut layered)?;
        }
    }
    if closure.misled > 0 {
        return Err("round differs on a closure instance".to_string());
    }
    report("closure", &closure);
    report("layered", &layered);
    Ok(lines)
}

/// Checks an instance once for each claim that can be withdrawn alone.
fn each_claim(laws: &[crate::input::Law], claims: &[Atom], counts: &mut Counts) -> Spent<()> {
    for withdrawn in 0..claims.len() {
        let listed = claims.iter().cloned().enumerate();
        let input = Input {
            constants: 3,
            laws: laws.to_vec(),
            claims: listed
                .map(|(at, claim)| stated(claim, at == withdrawn))
                .collect(),
        };
        instance(&input, counts)?;
    }
    Ok(())
}

/// Checks every arm on one instance, before and after its withdrawal.
fn instance(input: &Input, counts: &mut Counts) -> Spent<()> {
    counts.instances += 1;
    let atoms = input.atoms();
    let case = Case::new(input, &atoms)?;
    let mut tally = Tally::default();
    let references = [exhaustive(input, true), exhaustive(input, false)];
    let mut engine = Vec::new();
    for audit in [true, false] {
        for atom in &atoms {
            let own = explained(case.explain(atom, audit, None)?)?;
            engine.push(own.as_ref().map(form));
        }
    }
    for arm in [Arm::None, Arm::Every, Arm::Columns, Arm::Flat, Arm::Round] {
        let program = arm.program(&case.theory)?;
        let mut state = State::evaluate(&program, arm, case.scopes(true), &mut tally)?;
        let mut own = engine.iter();
        for (audit, reference) in [true, false].into_iter().zip(&references) {
            if !audit {
                if arm == Arm::Columns {
                    withdrawn(&case, &state, &atoms, counts)?;
                }
                state.withdraw(case.scopes(false), &mut tally)?;
            }
            holds(&case, &state, reference)?;
            if arm == Arm::None {
                continue;
            }
            for (atom, own) in atoms.iter().zip(&mut own) {
                let found = explain(&case, &state, audit, atom);
                if arm == Arm::Round {
                    let right = agrees(&case, audit, atom, found, reference)?;
                    counts.misled += u64::from(!right);
                    continue;
                }
                let found = found?;
                if found.as_ref().map(form) != *own {
                    return Err(format!("{} differs from the engine on {atom}", arm.name()));
                }
                let Some(found) = found else {
                    if reference.of(atom).is_some() {
                        return Err(format!("{} does not explain {atom}", arm.name()));
                    }
                    counts.absent += 1;
                    continue;
                };
                if arm == Arm::Columns {
                    damage(&case, audit, atom, &found, counts)?;
                }
                if !agrees(&case, audit, atom, Ok(Some(found)), reference)? {
                    return Err(format!("{} misses the height of {atom}", arm.name()));
                }
                counts.explained += 1;
            }
        }
    }
    Ok(())
}

/// Requires a state to hold exactly the facts of a reference, each of a
/// candidate at its height.
pub(crate) fn holds(case: &Case, state: &State<'_>, reference: &Heights) -> Spent<()> {
    if state.facts() != reference.len() as u64 {
        return Err(format!("{} holds other facts", state.arm.name()));
    }
    let mut free = 0;
    for (atom, height) in reference.facts() {
        let place = case.row(state.program, &atom)?;
        let (node, row) = place.ok_or("a fact without a row")?;
        let number = state.find(node, &row, &mut free)?;
        let number = number.ok_or_else(|| format!("{} lacks {atom}", state.arm.name()))?;
        let own = matches!(state.arm, Arm::Every | Arm::Columns | Arm::Flat);
        if own && u64::from(state.height(node, number)?) != height {
            return Err(format!(
                "{} has another height for {atom}",
                state.arm.name()
            ));
        }
    }
    Ok(())
}

/// The explanation of an atom from a state.
fn explain(case: &Case, state: &State<'_>, audit: bool, atom: &Atom) -> Spent<Option<Explanation>> {
    let Some((node, row)) = case.row(state.program, atom)? else {
        return Ok(None);
    };
    explanation(
        &case.theory,
        state,
        case.scopes(audit),
        (node, &row),
        &mut 0,
    )
}

/// Whether an explanation is the kernel's proof of the reference height, or
/// is absent where the reference lacks the atom.
fn agrees(
    case: &Case,
    audit: bool,
    atom: &Atom,
    found: Spent<Option<Explanation>>,
    reference: &Heights,
) -> Spent<bool> {
    let Ok(found) = found else {
        return Ok(false);
    };
    let height = match found {
        None => None,
        Some(found) => match case.check(atom, audit, found)? {
            Ok((height, _)) => Some(u64::from(height)),
            Err(_) => return Ok(false),
        },
    };
    Ok(height == reference.of(atom))
}

/// Damages an explanation in each way and requires the kernel to refuse
/// each. An altered step names the identity of what it uses.
fn damage(
    case: &Case,
    audit: bool,
    atom: &Atom,
    sound: &Explanation,
    counts: &mut Counts,
) -> Spent<()> {
    let mut refuse = |fault: usize, damaged: Explanation| {
        if case.check(atom, audit, damaged)?.is_ok() {
            return Err(format!("the kernel accepts a damaged {}", FAULTS[fault]));
        }
        counts.refused[fault] += 1;
        Ok(())
    };
    let theory = &case.theory;
    let constants = case.constants();
    let last = sound.derivation.steps.len() - 1;
    let mut cut = sound.clone();
    cut.derivation.steps = sound.derivation.steps[..last].into();
    cut.identities = sound.identities[..last].into();
    refuse(0, cut)?;
    let with = |at: usize, step: Step, identity: Digest| {
        let mut damaged = sound.clone();
        damaged.derivation.steps[at] = step;
        damaged.identities[at] = identity;
        damaged
    };
    for (at, step) in sound.derivation.steps.iter().enumerate() {
        let identity = sound.identities[at];
        let Step::Rule {
            rule,
            substitution,
            premises,
        } = step
        else {
            let Step::Claim(own) = step else { continue };
            let content = theory.claims()[*own as usize].content.term;
            let other = (0_u32..)
                .zip(theory.claims())
                .find(|(_, claim)| claim.content.term != content);
            if let Some((other, claim)) = other {
                refuse(4, with(at, Step::Claim(other), claim.identity))?;
            }
            continue;
        };
        for (other, named) in (0_u32..).zip(theory.rules()) {
            if other != *rule {
                let step = Step::Rule {
                    rule: other,
                    substitution: substitution.clone(),
                    premises: premises.clone(),
                };
                refuse(1, with(at, step, named.identity))?;
            }
        }
        for (place, term) in substitution.iter().enumerate() {
            if let Some(other) = constants.iter().find(|other| *other != term) {
                let mut substitution = substitution.clone();
                substitution[place] = *other;
                let step = Step::Rule {
                    rule: *rule,
                    substitution,
                    premises: premises.clone(),
                };
                refuse(2, with(at, step, identity))?;
            }
        }
        for later in [at, at + 1] {
            let mut premises = premises.clone();
            premises[0] = u32::try_from(later).map_err(text)?;
            let step = Step::Rule {
                rule: *rule,
                substitution: substitution.clone(),
                premises,
            };
            refuse(3, with(at, step, identity))?;
        }
    }
    for level in 0..sound.levels.len() {
        for table in 0..sound.levels[level].len() {
            let mut damaged = sound.clone();
            let held = &mut damaged.levels[level][table].rows;
            *held = held[1..].into();
            refuse(5, damaged)?;
        }
    }
    Ok(())
}

/// Checks each explanation that names a claim of `audit` under the scopes
/// after the withdrawal, and requires the kernel to refuse it.
fn withdrawn(case: &Case, state: &State<'_>, atoms: &[Atom], counts: &mut Counts) -> Spent<()> {
    let left = case.scopes(false);
    for atom in atoms {
        let Some(found) = explain(case, state, true, atom)? else {
            continue;
        };
        let claims = case.theory.claims();
        let mut steps = found.derivation.steps.iter();
        let named = |step: &Step| match step {
            Step::Claim(claim) => !left.contains(&claims[*claim as usize].scope),
            Step::Rule { .. } => false,
        };
        if steps.any(named) {
            if case.check(atom, false, found)?.is_ok() {
                return Err("the kernel accepts a withdrawn claim".to_string());
            }
            counts.refused[6] += 1;
        }
    }
    Ok(())
}
