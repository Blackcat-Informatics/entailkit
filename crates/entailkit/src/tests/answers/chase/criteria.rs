// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Joint acyclicity and restricted joint acyclicity: what they certify, the
//! check of their certificates, and the chases that run under them.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use entailkit_chase::certify;
use entailkit_evidence::source_identity;

use super::reference::{Named, Rows, structural};
use super::{
    ask, certified, closure, ledger, permutations, positions, proposal, stated, terminating,
};
use crate::{
    Argument, Block, BlockStep, ChaseRow, ChaseTable, Criterion, Evaluation, Information,
    Placeholder, Position, PreparedTheory, Reach, Refusals, Sign, Support, TerminationCertificate,
    Uncertain, Unsupported,
};

/// A witness of the first rule reaches `r` and `s` and never `p`, because
/// no rule writes `q`. The last rule needs one witness for another.
pub(super) const JOINT: [&str; 4] = [
    "p x > r x y",
    "r x y > s y",
    "s x, q x > p x",
    "s x > t x y",
];

/// Every member has a neighbour that is a member, and neighbours are mutual.
/// A witness has the member it was created for as its neighbour.
pub(super) const MUTUAL: [&str; 2] = ["p x > r x y, p y", "r x y > r y x"];

/// The criterion of some rules, whose certificate the kernel accepts, or
/// `None` for rules that no criterion covers.
pub(super) fn criterion(rules: &[&str]) -> Option<Criterion> {
    let (theory, _) = stated(rules, &[], &[]);
    let mut refusals = Refusals::default();
    let found = certify(&theory, &[], &mut refusals, &mut ledger());
    // Each criterion before the one that covers the rules refused them.
    let covering = found.as_ref().ok().map(TerminationCertificate::criterion);
    let before = Criterion::ALL.into_iter();
    let before = before.take_while(|&tried| Some(tried) != covering);
    let refused = refusals.iter().map(|(refusing, _)| refusing);
    assert!(refused.eq(before), "{rules:?} {refusals:?}");
    match found {
        Ok(certificate) => {
            let checked = terminating(&theory, &certificate).unwrap();
            assert_eq!(checked.criterion(), certificate.criterion());
            Some(certificate.criterion())
        }
        Err(refused) => {
            let part = Unsupported::Uncertified { rule: 0 };
            assert_eq!(refused, part.into(), "{rules:?}");
            None
        }
    }
}

/// INVARIANT: each criterion that refuses the rules is reported with a rule
/// that it fails at itself. The three pairs of rules need the second, the
/// third and the fourth criterion. A report that repeated the rule of
/// another criterion would send its reader to a rule that the criterion
/// covers.
#[test]
fn each_refusal_names_a_rule_of_its_own_criterion() {
    let (theory, _) = stated(
        &[
            "a x > ra x y",
            "ra x y, q y > a y",
            "b x > rb x y, b y",
            "rb x y > rb y x",
            "c x > rc x y, rc y x, sc x y",
            "rc x x > c x",
        ],
        &[],
        &[],
    );
    let mut refusals = Refusals::default();
    let found = certify(&theory, &[], &mut refusals, &mut ledger());
    assert_eq!(
        found.unwrap_err(),
        Unsupported::Uncertified { rule: 2 }.into()
    );
    let rules = refusals.iter().map(|(_, rule)| rule);
    assert!(rules.eq([0, 2, 4, 2, 2]), "{refusals:?}");
}

/// INVARIANT: a certificate names the first criterion that covers the
/// rules, and each criterion covers rules that the one before it does not.
/// An analysis that followed a value through one literal alone would lose
/// the joint case. The lists with no criterion change an atom or two of one
/// that has, so an analysis that took a rule over the neighbours for a block
/// without its whole body, or without the whole head, would certify them.
#[test]
fn each_criterion_covers_rules_that_the_one_before_does_not() {
    let weak = Some(Criterion::WeakAcyclicity);
    let joint = Some(Criterion::JointAcyclicity);
    let restricted = Some(Criterion::RestrictedJointAcyclicity);
    let cases: [(&[&str], _); 10] = [
        (&["p x > r x y"], weak),
        (&["p x > r x y", "r x y, q y > p y"], joint),
        (&["p x > r x y", "r x y, q x > p y"], None),
        (&JOINT, joint),
        (&MUTUAL, restricted),
        (&["p x > r x y, p y"], None),
        (&["p x > r x y, p y", "r x y > s y x"], None),
        // The value that satisfies the head is a constant of the rules.
        (&["p x > r x y, p y", "r x y > r y a", " > p a"], restricted),
        // The rule for the neighbour needs a row that is not presumed.
        (&["p x > r x y, p y", "r x y, q x > r y x"], None),
        // The neighbour is there, and it is not known to hold `s`.
        (&["p x, q x > r x y, p y, q y, s y", "r x y > r y x"], None),
    ];
    for (rules, expected) in cases {
        assert_eq!(criterion(rules), expected, "{rules:?}");
    }
}

pub(super) fn constant(name: &str) -> Named {
    Named::Constant(name.into())
}

pub(super) fn row(relation: &str, values: &[&Named]) -> (String, Vec<Named>) {
    let values = values.iter().map(|&value| value.clone());
    (relation.into(), values.collect())
}

/// The rows of the checked chase of some rules and facts.
pub(super) fn chased(rules: &[&str], facts: &[&str]) -> (Criterion, Rows) {
    let (theory, queries) = stated(rules, facts, &["c a"]);
    let report = ask(&theory, queries[0]);
    assert_eq!(report.evaluation, Evaluation::Completed);
    assert_eq!(report.information, Information::Neither);
    let chase = closure(&report);
    (chase.certificate.criterion(), structural(&theory, chase))
}

/// INVARIANT: a chase under each new criterion ends with exactly the rows
/// that follow by hand. A chase that did not test the head in the closed
/// rows would create a witness for each witness of the mutual rules.
#[test]
fn a_chase_under_each_criterion_has_the_rows_written_by_hand() {
    let (a, b) = (constant("a"), constant("b"));
    let (criterion, rows) = chased(&JOINT, &["p a", "q a", "r a b", "q b"]);
    assert_eq!(criterion, Criterion::JointAcyclicity);
    // `b` is the neighbour of `a` and becomes a member in the first pass.
    let next = Named::Witness(0, 0, [b.clone()].into());
    let of = |value: &Named| Named::Witness(3, 0, [value.clone()].into());
    let expected = [
        (row("p", &[&a]), 0),
        (row("p", &[&b]), 0),
        (row("q", &[&a]), 0),
        (row("q", &[&b]), 0),
        (row("r", &[&a, &b]), 0),
        (row("s", &[&b]), 0),
        (row("r", &[&b, &next]), 1),
        (row("s", &[&next]), 1),
        (row("t", &[&b, &of(&b)]), 1),
        (row("t", &[&next, &of(&next)]), 2),
    ];
    assert_eq!(rows, Rows::from(expected));

    let (criterion, rows) = chased(&MUTUAL, &["p a"]);
    assert_eq!(criterion, Criterion::RestrictedJointAcyclicity);
    let near = Named::Witness(0, 0, [a.clone()].into());
    let expected = [
        (row("p", &[&a]), 0),
        (row("p", &[&near]), 1),
        (row("r", &[&a, &near]), 1),
        (row("r", &[&near, &a]), 1),
    ];
    assert_eq!(rows, Rows::from(expected));
}

/// The fault of a certificate with one part of its argument changed.
fn forged(
    (theory, certificate): &(PreparedTheory, TerminationCertificate),
    change: &dyn Fn(&mut Vec<Reach>, &mut Vec<Block>),
) -> Uncertain {
    let mut forged = certificate.clone();
    let (mut reaches, mut blocks) = match &certificate.argument {
        Argument::Joint(reaches) => (reaches.to_vec(), Vec::new()),
        Argument::Restricted { reaches, blocks } => (reaches.to_vec(), blocks.to_vec()),
        _ => panic!("expected reaches"),
    };
    change(&mut reaches, &mut blocks);
    forged.argument = match &certificate.argument {
        Argument::Restricted { .. } => Argument::Restricted {
            reaches: reaches.into(),
            blocks: blocks.into(),
        },
        _ => Argument::Joint(reaches.into()),
    };
    let unchanged = forged == *certificate;
    assert!(!unchanged);
    terminating(theory, &forged).unwrap_err()
}

/// INVARIANT: the kernel rereads every obligation of a reach from the
/// rules. Each case changes one part of a certificate that is accepted, and
/// a check that trusted that part would accept it.
#[test]
fn a_forged_reach_is_refused() {
    let held = certified(&JOINT);
    let position = |reach: &Reach, name: &str| {
        let named = |relation| held.0.terms().symbol_name(relation).unwrap() == name;
        let mut positions = reach.positions.iter();
        positions
            .position(|position| named(position.relation))
            .unwrap()
    };
    let drop = |name: &'static str| {
        forged(&held, &|reaches, _| {
            let mut positions = reaches[0].positions.to_vec();
            positions.remove(position(&reaches[0], name));
            reaches[0].positions = positions.into();
        })
    };
    // The position the witness is created at, and one it is carried to.
    assert_eq!(drop("r"), Uncertain::Escape { entry: 0, rule: 0 });
    assert_eq!(drop("s"), Uncertain::Escape { entry: 0, rule: 1 });

    let level = forged(&held, &|reaches, _| reaches[1].rank = reaches[0].rank);
    assert_eq!(level, Uncertain::Precedence { entry: 0, rule: 3 });
    let missing = forged(&held, &|reaches, _| reaches.truncate(1));
    let (rule, variable) = (3, 0);
    assert_eq!(missing, Uncertain::Unreached { rule, variable });
    let twin = forged(&held, &|reaches, _| reaches.push(reaches[0].clone()));
    assert_eq!(twin, Uncertain::Reach { entry: 2 });
    let unknown = forged(&held, &|reaches, _| reaches[1].variable = 1);
    assert_eq!(unknown, Uncertain::Reach { entry: 1 });
    let unwritten = forged(&held, &|reaches, _| {
        reaches[0].positions[0].sign = Sign::Negative;
    });
    assert_eq!(unwritten, Uncertain::Reach { entry: 0 });
    let doubled = forged(&held, &|reaches, _| {
        let mut positions = reaches[0].positions.to_vec();
        positions.push(positions[0].clone());
        reaches[0].positions = positions.into();
    });
    assert_eq!(doubled, Uncertain::Reach { entry: 0 });
}

/// INVARIANT: a witness written beside a constant is read by an atom with a
/// variable in the place of the constant. The reach leaves out the position
/// the second rule carries the witness to, where it makes the first rule
/// fire again, and the chase of `p a` does not end. A check that looked the
/// read position up in the reach as it stands would accept that reach.
#[test]
fn a_reach_beside_a_constant_that_a_variable_reads_is_followed() {
    let (theory, _) = stated(&["p x > s x y a", "s x y z > p y"], &["p a"], &[]);
    let written = &theory.rules()[0].head[0];
    let mut position = positions(&theory, written).remove(1);
    position.constants[2] = Some(theory.arguments(written.term).unwrap()[2]);
    let short = Reach {
        rule: 0,
        variable: 0,
        positions: [position].into(),
        rank: 0,
    };
    let certificate = proposal(&theory, Argument::Joint([short].into()));
    let escape = Uncertain::Escape { entry: 0, rule: 1 };
    assert_eq!(terminating(&theory, &certificate), Err(escape));
}

/// A certificate written by hand for rules whose first one creates a
/// witness `y` in `r x y, p y`: the witness stands at every slot of both.
fn by_hand(theory: &PreparedTheory, rank: u32, block: Option<Block>) -> TerminationCertificate {
    let head = theory.rules()[0].head.iter();
    let positions = head.flat_map(|atom| positions(theory, atom));
    let reaches = [Reach {
        rule: 0,
        variable: 0,
        positions: positions.collect(),
        rank,
    }]
    .into();
    let argument = match block {
        None => Argument::Joint(reaches),
        Some(block) => Argument::Restricted {
            reaches,
            blocks: [block].into(),
        },
    };
    proposal(theory, argument)
}

/// INVARIANT: no order of the existential variables is accepted for rules
/// in which one needs itself. The reach is complete, so a check of the
/// positions alone, or one that let a rank be equal, would accept it.
#[test]
fn a_cyclic_order_is_refused_whatever_its_ranks() {
    let (theory, _) = stated(&["p x > r x y, p y"], &[], &[]);
    for rank in [0, 1, u32::MAX] {
        let cyclic = Uncertain::Precedence { entry: 0, rule: 0 };
        let certificate = by_hand(&theory, rank, None);
        assert_eq!(terminating(&theory, &certificate), Err(cyclic));
    }
}

/// The block that the mutual rules need, which the search finds.
fn block() -> Block {
    Block {
        rule: 0,
        variable: 0,
        creator: 0,
        witness: 0,
        steps: [BlockStep {
            rule: 1,
            substitution: [Placeholder::Creator(0), Placeholder::Creator(1)].into(),
            premises: [Support::CreatorHead(0)].into(),
        }]
        .into(),
        values: [Placeholder::Creator(0)].into(),
        head: [Support::Step(0), Support::CreatorBody(0)].into(),
    }
}

/// INVARIANT: rules whose chase does not end are refused with a false
/// block. The block says that the member a witness was created for is its
/// neighbour, which no rule derives. A check that took the block for its
/// word, or that compared its rows without their order of operands, would
/// certify an endless chase.
#[test]
fn a_false_block_certifies_no_endless_chase() {
    let (theory, _) = stated(&["p x > r x y, p y"], &[], &[]);
    let near = Block {
        steps: [].into(),
        head: [Support::CreatorHead(0), Support::CreatorBody(0)].into(),
        ..block()
    };
    let open = Err(Uncertain::Open { entry: 0 });
    let stated_open = by_hand(&theory, 0, Some(near));
    assert_eq!(terminating(&theory, &stated_open), open);
    // The derivation of the mutual rules, over a rule that derives another
    // relation.
    let (theory, _) = stated(&["p x > r x y, p y", "r x y > s y x"], &[], &[]);
    let other = by_hand(&theory, 0, Some(block()));
    assert_eq!(terminating(&theory, &other), open);
}

/// The fault of a certificate for rules that no criterion covers. Every
/// existential variable reaches every position that a head writes, and the
/// certificate holds one block. The rules hold no constant.
fn excused(rules: &[&str], block: Block) -> Uncertain {
    let (theory, _) = stated(rules, &[], &[]);
    assert!(certify(&theory, &[], &mut Refusals::default(), &mut ledger()).is_err());
    let mut everywhere = Vec::new();
    for atom in theory.rules().iter().flat_map(|rule| &rule.head) {
        for position in positions(&theory, atom) {
            if !everywhere.contains(&position) {
                everywhere.push(position);
            }
        }
    }
    let mut reaches = Vec::new();
    for (rule, law) in (0_u32..).zip(theory.rules()) {
        reaches.extend((0..law.existentials).map(|variable| Reach {
            rule,
            variable,
            positions: everywhere.clone().into(),
            rank: 0,
        }));
    }
    let argument = Argument::Restricted {
        reaches: reaches.into(),
        blocks: [block].into(),
    };
    terminating(&theory, &proposal(&theory, argument)).unwrap_err()
}

/// INVARIANT: a block excuses the variable it names and no other. A witness
/// of the first rule as `x` never fires the rule again, and as `y` it always
/// does, so the chase of `r a b` does not end. The replay of the block is
/// checked first and passes, or the fault would name the block. A check that
/// skipped the rule for each of its variables would certify the chase.
#[test]
fn a_block_excuses_no_other_variable() {
    let rules = ["r x y > r x z, s y z", "r x y, r y z > s z z"];
    let block = Block {
        steps: [BlockStep {
            rule: 1,
            substitution: [
                Placeholder::Creator(0),
                Placeholder::Creator(2),
                Placeholder::Blocked(1),
            ]
            .into(),
            premises: [Support::CreatorHead(0), Support::Body(0)].into(),
        }]
        .into(),
        values: [Placeholder::Blocked(1)].into(),
        head: [Support::Body(0), Support::Step(0)].into(),
        ..block()
    };
    let fault = Uncertain::Precedence { entry: 0, rule: 0 };
    assert_eq!(excused(&rules, block), fault);
}

/// INVARIANT: a block excuses the witness it names and no other of the same
/// firing. The witness `y` has the member it was created for as a neighbour
/// in both relations. The witness `z` has none, so each one creates the
/// next. A check that read the creating rule alone would certify the chase.
#[test]
fn a_block_excuses_no_other_witness_of_its_rule() {
    let rules = [
        "p x > r x y, p y, t x z, p z",
        "r x y > r y x",
        "r x y > t y x",
    ];
    let turned = |rule| BlockStep {
        rule,
        ..block().steps[0].clone()
    };
    let (near, member) = (Placeholder::Creator(0), Support::CreatorBody(0));
    let block = Block {
        steps: [turned(1), turned(2)].into(),
        values: [near, near].into(),
        head: [Support::Step(0), member, Support::Step(1), member].into(),
        ..block()
    };
    let fault = Uncertain::Precedence { entry: 1, rule: 0 };
    assert_eq!(excused(&rules, block), fault);
}

/// INVARIANT: a block excuses the witnesses of the rule it names and of no
/// other. A witness of the first rule satisfies the second with itself. A
/// witness of the second rule fires it again without end. A check that
/// skipped the second rule whatever had created the value would certify the
/// chase.
#[test]
fn a_block_excuses_no_witness_of_another_rule() {
    let rules = ["q x > r x y, p y", "p x > t x y, p y", "r x y > t y y"];
    let block = Block {
        rule: 1,
        steps: [BlockStep {
            rule: 2,
            ..block().steps[0].clone()
        }]
        .into(),
        values: [Placeholder::Creator(1)].into(),
        head: [Support::Step(0), Support::CreatorHead(1)].into(),
        ..block()
    };
    let fault = Uncertain::Precedence { entry: 1, rule: 1 };
    assert_eq!(excused(&rules, block), fault);
}

/// INVARIANT: a block excuses the one rule it names from the witness and no
/// other rule. A witness of the first rule satisfies that rule with itself,
/// and it is a `c`, so it fires the last rule. That rule creates a `p`,
/// which fires the first again, and the chase of `p a` does not end. Every
/// other obligation holds: the first rule has the higher rank and each
/// reach is closed. A check that excused the witness from every rule would certify
/// the chase.
#[test]
fn a_block_excuses_no_other_rule_from_its_witness() {
    let rules = ["p x > r x y, p y, c y", "r x y > r y y", "c x > t x y, p y"];
    let (theory, _) = stated(&rules, &[], &[]);
    assert!(certify(&theory, &[], &mut Refusals::default(), &mut ledger()).is_err());
    let written = |rule: usize, atom: usize| positions(&theory, &theory.rules()[rule].head[atom]);
    let (near, member, chosen) = (written(0, 0), written(0, 1), written(0, 2));
    let far = written(2, 0);
    let reach = |rule, rank, reached: [&[Position]; 4]| Reach {
        rule,
        variable: 0,
        positions: reached.concat().into(),
        rank,
    };
    let first = reach(0, 1, [&near, &member, &chosen, &far[..1]]);
    let last = reach(2, 0, [&far[1..], &member, &near[..1], &[]]);
    let itself = Placeholder::Creator(1);
    let block = Block {
        steps: [BlockStep {
            rule: 1,
            ..block().steps[0].clone()
        }]
        .into(),
        values: [itself].into(),
        head: [
            Support::Step(0),
            Support::CreatorHead(1),
            Support::CreatorHead(2),
        ]
        .into(),
        ..block()
    };
    let argument = Argument::Restricted {
        reaches: [first, last].into(),
        blocks: [block].into(),
    };
    let fault = Uncertain::Precedence { entry: 0, rule: 2 };
    let found = terminating(&theory, &proposal(&theory, argument));
    assert_eq!(found.unwrap_err(), fault);
}

/// INVARIANT: the kernel replays each step of a block and rereads its head.
/// Each case changes one part of a block that is accepted, and a check that
/// skipped that part would accept it.
#[test]
fn a_forged_block_is_refused() {
    let held = certified(&MUTUAL);
    let Argument::Restricted { blocks, .. } = &held.1.argument else {
        panic!("expected a restricted argument");
    };
    let expected = **blocks == [block()];
    assert!(expected);
    let changed = |change: &dyn Fn(&mut Block)| forged(&held, &|_, blocks| change(&mut blocks[0]));
    let removed = forged(&held, &|_, blocks| blocks.clear());
    assert_eq!(removed, Uncertain::Precedence { entry: 0, rule: 0 });
    let twin = forged(&held, &|_, blocks| blocks.push(block()));
    assert_eq!(twin, Uncertain::Block { entry: 1 });

    let unnamed: [&dyn Fn(&mut Block); 4] = [
        &|block| block.rule = 1,
        &|block| block.variable = 1,
        &|block| block.creator = 1,
        &|block| block.witness = 1,
    ];
    for change in unnamed {
        assert_eq!(changed(change), Uncertain::Block { entry: 0 });
    }
    let steps: [&dyn Fn(&mut BlockStep); 7] = [
        // The body of the first rule holds, and the rule creates a witness.
        &|step| {
            step.rule = 0;
            step.premises = [Support::CreatorBody(0)].into();
        },
        &|step| step.rule = 2,
        &|step| step.substitution.reverse(),
        &|step| step.substitution = [Placeholder::Creator(0)].into(),
        // The variable that holds the witness has no other value.
        &|step| step.substitution[1] = Placeholder::Blocked(0),
        &|step| step.premises = [Support::Step(0)].into(),
        &|step| step.premises = [].into(),
    ];
    for change in steps {
        let replay = Uncertain::Replay { entry: 0, step: 0 };
        assert_eq!(changed(&|block| change(&mut block.steps[0])), replay);
    }
    let heads: [&dyn Fn(&mut Block); 5] = [
        &|block| block.values = [Placeholder::Creator(1)].into(),
        &|block| block.values = [].into(),
        &|block| block.head[0] = Support::CreatorHead(0),
        &|block| block.head[1] = Support::Body(1),
        &|block| block.head = [Support::Step(0)].into(),
    ];
    for change in heads {
        assert_eq!(changed(change), Uncertain::Open { entry: 0 });
    }
}

/// INVARIANT: the existential variables of one rule are apart. A firing
/// creates one witness for each, and one trigger is active when no pair of
/// values satisfies the head together. The reach of one variable does not
/// hold for the other. An engine that kept one witness for a rule would give
/// `y` and `z` one value, and one that tested each variable alone would not
/// fire in the second case.
#[test]
fn the_existential_variables_of_a_rule_are_apart() {
    let rules = ["p x > r x y, s x z, t y z", "r x y > e y", "s x y > d y"];
    let a = constant("a");
    let (_, rows) = chased(&rules, &["p a"]);
    let first = Named::Witness(0, 0, [a.clone()].into());
    let second = Named::Witness(0, 1, [a.clone()].into());
    let expected = [
        (row("p", &[&a]), 0),
        (row("r", &[&a, &first]), 1),
        (row("s", &[&a, &second]), 1),
        (row("t", &[&first, &second]), 1),
        (row("e", &[&first]), 1),
        (row("d", &[&second]), 1),
    ];
    assert_eq!(rows, Rows::from(expected));
    let filled = |last: &str| chased(&rules, &["p a", "r a b", "s a k", last]).1.len();
    // Six rows close the facts, and the firing adds five.
    assert_eq!(filled("t k b"), 11);
    assert_eq!(filled("t b k"), 6);

    // Only `y` is carried back to `p`, and only beside `q`.
    let held = certified(&["p x > r x y, s x z", "r x y, q y > p y", "s x y > r y x"]);
    let Argument::Joint(reaches) = &held.1.argument else {
        panic!("expected a joint argument");
    };
    assert_eq!(reaches.len(), 2);
    let swapped = forged(&held, &|reaches, _| {
        let variables = [reaches[1].variable, reaches[0].variable];
        for (reach, variable) in reaches.iter_mut().zip(variables) {
            reach.variable = variable;
        }
    });
    assert_eq!(swapped, Uncertain::Escape { entry: 1, rule: 0 });
}

/// INVARIANT: the evidence of a chase under a block does not depend on the
/// order of the rules and the facts. A certificate that numbered its rules
/// or its steps in the identity would give one for each order.
#[test]
fn every_order_of_mutual_rules_gives_one_evidence_identity() {
    let rules = [MUTUAL[0], MUTUAL[1], "r x y > s y x", "s x y > t x z, e z"];
    let mut identities = BTreeSet::new();
    for rules in permutations(&rules) {
        for facts in permutations(&["p a", "p b"]) {
            let (theory, queries) = stated(&rules, &facts, &["p a"]);
            let report = ask(&theory, queries[0]);
            let criterion = closure(&report).certificate.criterion();
            assert_eq!(criterion, Criterion::RestrictedJointAcyclicity);
            identities.insert(report.identities.closure.unwrap());
        }
    }
    assert_eq!(identities.len(), 1);
}

/// INVARIANT: the identity of evidence under weak acyclicity is a stated
/// value. An identity that counted the parts that only the other criteria
/// have would change it.
#[test]
fn evidence_under_weak_acyclicity_keeps_its_identity() {
    let rules = ["c x > s x y, d y", "s x y > e y"];
    let (theory, queries) = stated(&rules, &["c a", "c b", "s b b", "d b"], &["c a"]);
    let identity = ask(&theory, queries[0]).identities.closure.unwrap();
    let stated = "7d40a269b6de5632f37ccf851fe8d875870a4e62845c28645d1155ff05576f78";
    assert_eq!(identity.to_string(), stated);
}

/// INVARIANT: the identity of a chase covers the content of its rows and not
/// how its tables list them. A relation can have several tables, a row can
/// repeat and a table can be empty. The pass of a row is content, also where
/// another row has the same values.
#[test]
fn the_identity_of_a_chase_covers_its_rows_and_not_their_listing() {
    let rules = ["c x > s x y, d y", "s x y > e y"];
    let (theory, queries) = stated(&rules, &["c a", "c b", "s b b", "d b"], &["c a"]);
    let mut chase = closure(&ask(&theory, queries[0])).clone();
    let identity = chase.identity(&theory).unwrap();

    let mut tables = Vec::new();
    for table in chase.tables.iter().rev() {
        let of = |rows: Vec<ChaseRow>| ChaseTable {
            rows: rows.into(),
            ..table.clone()
        };
        let mut rows = table.rows.to_vec();
        rows.reverse();
        tables.push(of(rows[..1].to_vec()));
        tables.insert(0, of(rows));
        let mut empty = of(Vec::new());
        empty.sign = Sign::Negative;
        tables.extend([of(Vec::new()), empty]);
    }
    chase.tables = tables.into();
    assert_eq!(chase.identity(&theory), Ok(identity));

    let mut rows = chase.tables[0].rows.to_vec();
    let mut later = rows[0].clone();
    later.pass += 1;
    rows.push(later);
    chase.tables[0].rows = rows.into();
    assert_ne!(chase.identity(&theory), Ok(identity));
}

/// INVARIANT: the source of a certificate names a set of scopes. A caller that
/// lists a scope twice reads the same claims, so the certificate still holds.
#[test]
fn the_identity_of_a_source_counts_a_repeated_scope_once() {
    let (theory, _) = stated(&["c x > s x y"], &["c a"], &[]);
    let scope = theory.scope("survey").unwrap();
    let once = source_identity(&theory, [scope]).unwrap();
    assert_eq!(source_identity(&theory, [scope, scope]), Ok(once));
    assert_ne!(source_identity(&theory, []), Ok(once));
}

/// The six rules of RDFS over one relation of triples: `rdfs2`, `rdfs3`,
/// `rdfs5`, `rdfs7`, `rdfs9` and `rdfs11`.
const RDFS: [&str; 6] = [
    "t w dom x, t u w v > t u type x",
    "t w rng x, t u w v > t v type x",
    "t u subp v, t v subp w > t u subp w",
    "t w subp x, t u w v > t u x v",
    "t u sub v, t w type u > t w type v",
    "t u sub v, t v sub w > t u sub w",
];

/// The four existential rules of RDF and RDFS with one witness for each
/// literal and each triple term: `rdfD1`, `rdfD1a`, `rdfs14` and `rdfs14a`.
/// No rule over the triples writes the relations of the literals, of the
/// triple terms and of their witnesses.
const SURROGATES: [&str; 6] = [
    "literal w > surrogate w x, t x type string",
    "t u v w, surrogate w x > t u v x",
    " > t x type string",
    "tripled w > reifier w x, t x type proposition",
    "t u v w, reifier w x > t u v x",
    " > t x type proposition",
];

/// INVARIANT: the existential rules of RDF and RDFS end with the rules of
/// RDFS when each literal has one witness, over a graph whose literal is a
/// class. The witness of the literal is then a member of its own literal and
/// takes its place in every triple. An analysis that did not tell the
/// literals from the triples would refuse the rules.
#[test]
fn the_rdf_rules_end_with_one_witness_for_each_literal() {
    let rules = [&RDFS[..], &SURROGATES[..]].concat();
    let facts = [
        "t item note lit",
        "t string sub lit",
        "t item cites told",
        "literal lit",
        "tripled told",
    ];
    let (theory, queries) = stated(&rules, &facts, &["t item type string"]);
    let report = ask(&theory, queries[0]);
    assert_eq!(report.evaluation, Evaluation::Completed);
    assert_eq!(report.information, Information::Neither);
    let chase = closure(&report);
    let criterion = chase.certificate.criterion();
    assert_eq!(criterion, Criterion::WeakAcyclicity);

    let witnesses = |facts: &[&str]| {
        let (theory, queries) = stated(&rules, facts, &["t item type string"]);
        closure(&ask(&theory, queries[0])).witnesses.len()
    };
    // One for the literal, one for the triple term and one for each class
    // that must have a member. A member among the facts takes the place of
    // one of the last two.
    assert_eq!(chase.witnesses.len(), 4);
    let typed = [&facts[..], &["t item type string"]].concat();
    assert_eq!(witnesses(&typed), 3);

    let rows = structural(&theory, chase);
    let own = |rule, name| Named::Witness(rule, 0, [constant(name)].into());
    let (literal, told) = (own(6, "lit"), own(9, "told"));
    let [item, note, cites, is, class] = ["item", "note", "cites", "type", "lit"].map(constant);
    let held = [
        row("t", &[&item, &note, &literal]),
        row("t", &[&item, &cites, &told]),
        row("t", &[&literal, &is, &class]),
        row("t", &[&literal, &is, &literal]),
        row("t", &[&told, &is, &constant("proposition")]),
    ];
    for row in held {
        assert!(rows.contains_key(&row), "{row:?}");
    }
    assert!(!rows.contains_key(&row("t", &[&item, &is, &literal])));
}

/// INVARIANT: the form that creates a witness for each triple with a
/// literal is refused, alone and with the rules of RDFS. Over the graph of
/// the test above each witness becomes the subject of a triple with the same
/// literal, so the chase does not end.
#[test]
fn the_rdf_rule_with_a_witness_for_each_triple_is_refused() {
    let each = "literal w, t u v w > t u v x, t x type string";
    assert_eq!(criterion(&[each]), None);
    assert_eq!(criterion(&[&[each][..], &RDFS[..]].concat()), None);
}

/// BOUNDARY: a new position of a reach is compared with each place that a
/// body reads, and those found before are not compared again. The witness
/// passes from one constant to the next, so twice the rules make twice the
/// positions and twice the places. A search that compared every position
/// again for each new one would take eight times the steps.
#[test]
fn a_reach_compares_each_position_once_with_a_place() {
    let steps = |length: usize| {
        let copies = (0..length).map(|at| alloc::format!("r x c{at} > r x c{}", at + 1));
        let mut rules: Vec<String> = copies.collect();
        rules.push("p x > r y c0, q x y".into());
        rules.push("q x y, k y > p y".into());
        let rules: Vec<&str> = rules.iter().map(String::as_str).collect();
        let (theory, _) = stated(&rules, &[], &[]);
        let mut spent = ledger();
        let certificate = certify(&theory, &[], &mut Refusals::default(), &mut spent).unwrap();
        assert_eq!(certificate.criterion(), Criterion::JointAcyclicity);
        spent.work().steps
    };
    let (half, whole) = (steps(64), steps(128));
    assert!(whole < 5 * half, "{half} {whole}");
}

/// BOUNDARY: a place of a head is compared with a place of a body once for all
/// existential variables. Every witness here passes through the same
/// positions. An analysis that compared them again for each of the witnesses
/// would take about eight times the steps for sixteen of them.
#[test]
fn the_reaches_of_a_theory_share_their_comparisons() {
    let steps = |number: usize| {
        let copies = (0..64).map(|at| alloc::format!("r x c{at} > r x c{}", at + 1));
        let mut rules: Vec<String> = copies.collect();
        rules.extend((0..number).map(|at| alloc::format!("p{at} x > r y c0, q x y")));
        rules.push("q x y, k y > p0 y".into());
        let rules: Vec<&str> = rules.iter().map(String::as_str).collect();
        let (theory, _) = stated(&rules, &[], &[]);
        let mut spent = ledger();
        let certificate = certify(&theory, &[], &mut Refusals::default(), &mut spent).unwrap();
        assert_eq!(certificate.criterion(), Criterion::JointAcyclicity);
        spent.work().steps
    };
    let (one, many) = (steps(1), steps(16));
    assert!(many < 4 * one, "{one} {many}");
}

/// BOUNDARY: a rule that a witness of its own fires again refuses the
/// restricted criterion before a block is searched for any other rule. Each
/// rule here is one, and each reads the witnesses of all. An analysis that
/// searched every pair first would read all of the rules for each pair of
/// them.
#[test]
fn a_rule_that_its_own_witness_fires_is_refused_without_the_other_searches() {
    let steps = |number: usize| {
        let rules: Vec<String> = (0..number)
            .map(|at| alloc::format!("p x > r{at} x y, p y"))
            .collect();
        let rules: Vec<&str> = rules.iter().map(String::as_str).collect();
        let (theory, _) = stated(&rules, &[], &[]);
        let (mut refusals, mut spent) = (Refusals::default(), ledger());
        let refused = certify(&theory, &[], &mut refusals, &mut spent).unwrap_err();
        assert_eq!(refused, Unsupported::Uncertified { rule: 0 }.into());
        let restricted = (Criterion::RestrictedJointAcyclicity, 0);
        assert!(refusals.iter().any(|refusal| refusal == restricted));
        spent.work().steps
    };
    let (half, whole) = (steps(32), steps(64));
    assert!(whole < 5 * half, "{half} {whole}");
}
