// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Closed first-order sentences in a supplied finite structure.

use alloc::vec;
use alloc::vec::Vec;

use crate::finite::Argument::{Name as N, Variable as V};
use crate::finite::{
    Argument, Binding, Carrier, Ending, FiniteFault, FiniteInput, Formula, Name, Relation,
    SENTENCES, Settled, Strategy, StrategyFault, Structure, Unsettled, Unstructured, Variable,
};
use crate::{
    Cancellation, Completeness, Digest, Engine, HostGrant, Information, Input, ResourceEnvelope,
    ScopeGrant, Stop,
};

const THINGS: &[Carrier<'_>] = &[Carrier {
    name: "thing",
    size: 3,
}];
const XYZ: &[Variable<'_>] = &[
    Variable { name: "x", sort: 0 },
    Variable { name: "y", sort: 0 },
    Variable { name: "z", sort: 0 },
];

fn engine(resource: ResourceEnvelope) -> Engine {
    Engine::new(HostGrant {
        resource,
        scopes: ScopeGrant::Any,
    })
}

fn open() -> Engine {
    engine(ResourceEnvelope::UNBOUNDED)
}

fn read(input: FiniteInput<'_>) -> Structure<'_> {
    let read = open().read_structure(input, &Cancellation::new());
    read.expect("the input is a structure")
}

fn faults(input: FiniteInput<'_>) -> Vec<(alloc::string::String, FiniteFault)> {
    match open().read_structure(input, &Cancellation::new()) {
        Err(Unstructured::Faults(faults)) => faults
            .iter()
            .map(|fault| (alloc::format!("{}", fault.path()), fault.cause().clone()))
            .collect(),
        other => panic!("the input was not refused: {other:?}"),
    }
}

/// The checked sentences of a structure that all have a value.
fn settled(structure: &Structure<'_>) -> Vec<Settled> {
    let engine = open();
    let resource = ResourceEnvelope::UNBOUNDED;
    let report = engine.evaluate_sentences(structure, &resource, &Cancellation::new());
    assert_eq!(report.evaluation, Ending::Completed);
    assert_eq!(report.input, Input::Valid);
    assert_eq!(report.information, Information::NotEvaluated);
    let fragment = SENTENCES;
    assert_eq!(report.completeness, Completeness::Complete { fragment });
    assert_eq!(report.settled.len(), structure.sentences().len());
    for (position, each) in (0..).zip(&report.settled) {
        let again = engine.verify_sentence(structure, position, &each.strategy);
        assert_eq!(again.as_ref(), Ok(&each.valuation));
        assert_eq!(each.valuation.structure(), structure.identity());
    }
    report.settled
}

/// `between(x, y, z)` with the sentence: for every x some y has
/// `between(x, y, z)` for every z.
fn alternating<'a>(relations: &'a [Relation<'a>]) -> FiniteInput<'a> {
    FiniteInput {
        carriers: THINGS,
        relations,
        variables: XYZ,
        formulas: &[
            Formula::Atom {
                relation: 0,
                arguments: &[V(0), V(1), V(2)],
            },
            Formula::ForAll {
                variable: 2,
                body: 0,
            },
            Formula::Exists {
                variable: 1,
                body: 1,
            },
            Formula::ForAll {
                variable: 0,
                body: 2,
            },
        ],
        sentences: &[3],
        ..FiniteInput::default()
    }
}

fn ternary<'a>(extension: &'a [&'a [u32]]) -> Relation<'a> {
    Relation {
        name: "between",
        arguments: &[0, 0, 0],
        extension: Some(extension),
    }
}

/// INVARIANT: the order of a tuple and the order of the quantifiers count.
/// One tuple with its last two elements exchanged turns the sentence false,
/// and the evidence names the element for which no witness is left.
#[test]
fn one_exchanged_tuple_falsifies_alternating_quantifiers() {
    let rows: [&[u32]; 9] = [
        &[0, 1, 0],
        &[0, 1, 1],
        &[0, 1, 2],
        &[1, 2, 0],
        &[1, 2, 1],
        &[1, 2, 2],
        &[2, 0, 0],
        &[2, 0, 1],
        &[2, 0, 2],
    ];
    let relations = [ternary(&rows)];
    let structure = read(alternating(&relations));
    let [sentence] = &settled(&structure)[..] else {
        panic!("there is one sentence");
    };
    assert!(sentence.valuation.holds());
    // The witnesses of y for x = 0, 1 and 2, in the order of the evaluation.
    assert_eq!(*sentence.strategy.choices, [1, 2, 0]);
    assert_eq!(sentence.valuation.decisive(), 3);
    assert_eq!(sentence.valuation.assignment(), &[]);

    let mut changed = rows;
    changed[3] = &[1, 0, 2];
    let relations = [ternary(&changed)];
    let other = read(alternating(&relations));
    assert_eq!(other.sentences(), structure.sentences());
    assert_ne!(other.identity(), structure.identity());
    let [falsified] = &settled(&other)[..] else {
        panic!("there is one sentence");
    };
    let valuation = &falsified.valuation;
    assert!(!valuation.holds() && !valuation.value());
    // `exists y. forall z. between(x, y, z)` is false with x = 1.
    assert_eq!(valuation.decisive(), 2);
    let expected = Binding {
        variable: 0,
        element: 1,
    };
    assert_eq!(valuation.assignment(), &[expected]);
    // The strategy also answers each y: a z for which the tuple is missing.
    assert_eq!(*falsified.strategy.choices, [0, 0, 0, 1]);

    // The evidence of one interpretation is refused for the other.
    let crossed = open().verify_sentence(&other, 0, &sentence.strategy);
    let fault = StrategyFault::Structure {
        expected: other.identity(),
        found: structure.identity(),
    };
    assert_eq!(crossed, Err(Unsettled::Fault(fault)));
}

/// BOUNDARY: names are compared by what they denote, an empty extension is an
/// interpretation and a missing one is none.
#[test]
fn an_empty_extension_differs_from_a_missing_one() {
    let names = [("hesperus", 1), ("phosphorus", 1), ("mars", 2)];
    let names = names.map(|(name, element)| Name {
        name,
        sort: 0,
        denotes: Some(element),
    });
    let relation = |extension| Relation {
        name: "star",
        arguments: &[0],
        extension,
    };
    let formulas = [
        Formula::Equal(N(0), N(1)),
        Formula::Equal(N(0), N(2)),
        Formula::Atom {
            relation: 0,
            arguments: &[N(0)],
        },
        Formula::Not(2),
    ];
    let empty = [relation(Some(&[]))];
    let input = FiniteInput {
        carriers: THINGS,
        names: &names,
        relations: &empty,
        formulas: &formulas,
        sentences: &[0, 1, 2, 3],
        ..FiniteInput::default()
    };
    let structure = read(input);
    let values: Vec<_> = settled(&structure)
        .iter()
        .map(|it| it.valuation.holds())
        .collect();
    assert_eq!(values, [true, false, false, true]);

    let missing = [relation(None)];
    let refused = faults(FiniteInput {
        relations: &missing,
        ..input
    });
    let name = "star".into();
    let expected = FiniteFault::Uninterpreted { name };
    assert_eq!(refused, [("relations[0].extension".into(), expected)]);

    let mut unnamed = names;
    unnamed[2].denotes = None;
    let refused = faults(FiniteInput {
        names: &unnamed,
        ..input
    });
    let name = "mars".into();
    let expected = FiniteFault::Uninterpreted { name };
    assert_eq!(refused, [("names[2].denotes".into(), expected)]);
}

/// Relations with each fault that one can have but a missing extension.
const FAULTY: &[Relation<'_>] = &[
    Relation {
        name: "r",
        arguments: &[0, 1],
        extension: Some(&[&[0, 2], &[0], &[3, 0]]),
    },
    Relation {
        name: "r",
        arguments: &[4],
        extension: Some(&[]),
    },
];

/// Sorts of which the last has an empty domain.
const SORTS: &[Carrier<'_>] = &[
    THINGS[0],
    Carrier {
        name: "part",
        size: 2,
    },
    Carrier {
        name: "void",
        size: 0,
    },
];

/// BOUNDARY: each part outside the fragment is refused by name at its place.
#[test]
fn an_input_outside_the_fragment_is_refused_at_its_place() {
    let formulas = [
        Formula::Atom {
            relation: 0,
            arguments: &[V(0)],
        },
        Formula::Atom {
            relation: 0,
            arguments: &[V(0), V(1)],
        },
        Formula::Equal(V(0), V(9)),
        Formula::And(&[0, 3]),
        Formula::ForAll {
            variable: 7,
            body: 0,
        },
        Formula::Atom {
            relation: 5,
            arguments: &[],
        },
    ];
    let input = FiniteInput {
        carriers: SORTS,
        relations: FAULTY,
        functions: &["successor"],
        definitions: &["proper-part"],
        variables: XYZ,
        formulas: &formulas,
        sentences: &[0, 6],
        ..FiniteInput::default()
    };
    let name = |name: &str| name.into();
    let element = |size, given| FiniteFault::Element { size, given };
    let arity = |accepted, given| FiniteFault::WrongArity { accepted, given };
    let expected = [
        (
            "relations[1].name",
            FiniteFault::Repeated { name: name("r") },
        ),
        ("carriers[2].size", FiniteFault::EmptyDomain),
        (
            "functions[0]",
            FiniteFault::Function {
                name: name("successor"),
            },
        ),
        (
            "definitions[0]",
            FiniteFault::Definition {
                name: name("proper-part"),
            },
        ),
        ("relations[0].extension[0][1]", element(2, 2)),
        ("relations[0].extension[1]", arity(2, 1)),
        ("relations[0].extension[2][0]", element(3, 3)),
        ("relations[1].arguments[0]", FiniteFault::Position),
        ("formulas[0].arguments", arity(2, 1)),
        ("formulas[1].arguments[1]", FiniteFault::IllSorted),
        ("formulas[2].second", FiniteFault::Position),
        ("formulas[3].parts[1]", FiniteFault::Position),
        ("formulas[4].variable", FiniteFault::Position),
        ("formulas[5].relation", FiniteFault::Position),
        ("sentences[1]", FiniteFault::Position),
    ];
    let expected = expected.map(|(path, fault)| (path.into(), fault));
    assert_eq!(faults(input), expected);
}

/// REGRESSION: a variable is bound only within the body of its quantifier,
/// also when another branch or an inner quantifier binds it.
#[test]
fn a_variable_has_the_element_of_its_innermost_quantifier() {
    let relations = [Relation {
        name: "p",
        arguments: &[0],
        extension: Some(&[&[1]]),
    }];
    let x = Formula::Atom {
        relation: 0,
        arguments: &[V(0)],
    };
    let formulas = [
        x,
        Formula::Exists {
            variable: 0,
            body: 0,
        },
        Formula::Not(0),
        // The body reads x after the inner quantifier has ended.
        Formula::And(&[1, 2]),
        Formula::Exists {
            variable: 0,
            body: 3,
        },
        // Here x is free in the second part.
        Formula::And(&[1, 0]),
        Formula::Exists {
            variable: 1,
            body: 5,
        },
    ];
    let input = FiniteInput {
        carriers: THINGS,
        relations: &relations,
        variables: XYZ,
        formulas: &formulas,
        sentences: &[4],
        ..FiniteInput::default()
    };
    let structure = read(input);
    let [sentence] = &settled(&structure)[..] else {
        panic!("there is one sentence");
    };
    assert!(sentence.valuation.holds());
    let expected = Binding {
        variable: 0,
        element: 0,
    };
    assert_eq!(sentence.valuation.assignment(), &[expected]);

    let refused = faults(FiniteInput {
        sentences: &[6],
        ..input
    });
    let name = "x".into();
    let expected = FiniteFault::FreeVariable { name };
    assert_eq!(refused, [("formulas[0].arguments[0]".into(), expected)]);
}

/// INVARIANT: an identity covers content and not presentation. A host stores
/// these digests.
#[test]
fn identities_ignore_order_sharing_and_variable_names() {
    let first = [
        Relation {
            name: "p",
            arguments: &[0],
            extension: Some(&[&[1], &[2]]),
        },
        Relation {
            name: "q",
            arguments: &[],
            extension: Some(&[&[]]),
        },
    ];
    let second = [
        first[1],
        Relation {
            extension: Some(&[&[2], &[1], &[2]]),
            ..first[0]
        },
    ];
    let atom = |relation, arguments| Formula::Atom {
        relation,
        arguments,
    };
    let shared = [
        atom(0, &[V(0)]),
        Formula::Or(&[0, 0]),
        Formula::Exists {
            variable: 0,
            body: 1,
        },
    ];
    let spelled = [
        atom(1, &[V(2)]),
        atom(1, &[V(2)]),
        Formula::Or(&[0, 1]),
        Formula::Exists {
            variable: 2,
            body: 2,
        },
    ];
    let input = FiniteInput {
        carriers: THINGS,
        relations: &first,
        variables: XYZ,
        formulas: &shared,
        sentences: &[2],
        ..FiniteInput::default()
    };
    let one = read(input);
    let two = read(FiniteInput {
        relations: &second,
        formulas: &spelled,
        sentences: &[3],
        ..input
    });
    assert_eq!(one.identity(), two.identity());
    assert_eq!(one.sentences(), two.sentences());
    let swapped = [shared[0], Formula::And(&[0, 0]), shared[2]];
    let three = read(FiniteInput {
        formulas: &swapped,
        ..input
    });
    assert_ne!(one.sentences(), three.sentences());
    let strategies = [&one, &two].map(|it| settled(it)[0].strategy.identity());
    assert_eq!(strategies[0], strategies[1]);
}

/// INVARIANT: an identity covers each part of the content. A value is bound
/// to its input through these digests alone, so two inputs of one digest
/// would share evidence.
#[test]
fn identities_differ_with_each_part_of_the_content() {
    let relations = [Relation {
        name: "r",
        arguments: &[0, 0],
        extension: Some(&[&[0, 1]]),
    }];
    let names = [("a", 0), ("b", 1)].map(|(name, element)| Name {
        name,
        sort: 0,
        denotes: Some(element),
    });
    let closed = |arguments| {
        [
            Formula::Atom {
                relation: 0,
                arguments,
            },
            Formula::ForAll {
                variable: 1,
                body: 0,
            },
            Formula::ForAll {
                variable: 0,
                body: 1,
            },
        ]
    };
    let formulas = closed(&[V(0), V(1)]);
    let input = FiniteInput {
        carriers: THINGS,
        names: &names,
        relations: &relations,
        variables: XYZ,
        formulas: &formulas,
        sentences: &[2],
        ..FiniteInput::default()
    };
    let structure = read(input);

    let mut moved = names;
    moved[0].denotes = Some(2);
    let moved = read(FiniteInput {
        names: &moved,
        ..input
    });
    let wider = [Carrier {
        size: 4,
        ..THINGS[0]
    }];
    let wider = read(FiniteInput {
        carriers: &wider,
        ..input
    });
    for other in [&moved, &wider] {
        assert_ne!(other.identity(), structure.identity());
        assert_eq!(other.sentences(), structure.sentences());
    }

    let mut sentences = Vec::from([structure.sentences()[0]]);
    let arguments: [&[Argument]; 3] = [&[V(1), V(0)], &[V(0), N(0)], &[V(0), N(1)]];
    for arguments in arguments {
        let formulas = closed(arguments);
        let other = read(FiniteInput {
            formulas: &formulas,
            ..input
        });
        assert_eq!(other.identity(), structure.identity());
        assert!(!sentences.contains(&other.sentences()[0]), "{arguments:?}");
        sentences.push(other.sentences()[0]);
    }
}

/// BOUNDARY: each variable ranges over its own sort, an atom with no argument
/// holds or fails as a whole, and an equation between two sorts is refused.
#[test]
fn each_variable_ranges_over_its_own_sort() {
    let variables = [
        Variable { name: "x", sort: 0 },
        Variable { name: "p", sort: 1 },
    ];
    let relations = [
        Relation {
            name: "has",
            arguments: &[0, 1],
            extension: Some(&[&[0, 0], &[1, 1], &[2, 0]]),
        },
        Relation {
            name: "open",
            arguments: &[],
            extension: Some(&[&[]]),
        },
    ];
    let formulas = [
        Formula::Atom {
            relation: 0,
            arguments: &[V(0), V(1)],
        },
        Formula::Atom {
            relation: 1,
            arguments: &[],
        },
        Formula::And(&[0, 1]),
        Formula::Exists {
            variable: 1,
            body: 2,
        },
        Formula::ForAll {
            variable: 0,
            body: 3,
        },
        Formula::ForAll {
            variable: 1,
            body: 0,
        },
        Formula::Exists {
            variable: 0,
            body: 5,
        },
    ];
    let input = FiniteInput {
        carriers: &SORTS[..2],
        relations: &relations,
        variables: &variables,
        formulas: &formulas,
        sentences: &[4, 6],
        ..FiniteInput::default()
    };
    let structure = read(input);
    let settled = settled(&structure);
    let values: Vec<_> = settled.iter().map(|it| it.valuation.holds()).collect();
    assert_eq!(values, [true, false]);
    // The least element of the second sort for each of the three things.
    assert_eq!(*settled[0].strategy.choices, [0, 1, 0]);

    let refused = faults(FiniteInput {
        formulas: &[Formula::Equal(V(0), V(1))],
        sentences: &[],
        ..input
    });
    let expected = ("formulas[0].second".into(), FiniteFault::IllSorted);
    assert_eq!(refused, [expected]);
}

/// REGRESSION: work that grows with the input takes steps and every path of
/// a refusal is held as memory. A table of the variables that took no step
/// for its size, or paths that only the allocator saw, would pass a ceiling
/// that they exceed. A variable that is bound again is listed once, at the
/// place of its inner quantifier.
#[test]
fn a_ceiling_covers_the_variables_and_the_paths() {
    let formulas = [
        Formula::And(&[]),
        Formula::Exists {
            variable: 0,
            body: 0,
        },
        Formula::Exists {
            variable: 1,
            body: 1,
        },
        Formula::Exists {
            variable: 0,
            body: 2,
        },
    ];
    let spent = |variables: &[Variable<'_>]| {
        let structure = read(FiniteInput {
            carriers: THINGS,
            variables,
            formulas: &formulas,
            sentences: &[3],
            ..FiniteInput::default()
        });
        let report = open().evaluate_sentences(
            &structure,
            &ResourceEnvelope::UNBOUNDED,
            &Cancellation::new(),
        );
        let [sentence] = &report.settled[..] else {
            panic!("there is one sentence");
        };
        let bound = [(1, 0), (0, 0)].map(|(variable, element)| Binding { variable, element });
        assert_eq!(sentence.valuation.assignment(), bound);
        report.spend
    };
    let (few, many) = (spent(&[XYZ[0]; 8]), spent(&vec![XYZ[0]; 808]));
    // Eight elements of eight bytes fill a line.
    assert_eq!(many.search - few.search, 100);
    assert_eq!(many.checking - few.checking, 100);

    // Each element is outside its sort, and its path has five segments.
    let rows: Vec<&[u32]> = vec![&[3, 3, 3, 3]; 256];
    let relations = [Relation {
        name: "r",
        arguments: &[0, 0, 0, 0],
        extension: Some(&rows),
    }];
    let input = FiniteInput {
        carriers: THINGS,
        relations: &relations,
        ..FiniteInput::default()
    };
    let refused = faults(input);
    assert_eq!(refused.len(), 1024);
    assert_eq!(refused[1023].0, "relations[0].extension[255][3]");
    let path = size_of::<crate::Segment>() * 5;
    let kept = size_of::<crate::Diagnostic<FiniteFault>>() + path;
    let resource = ResourceEnvelope {
        memory: 1024 * kept as u64,
        ..ResourceEnvelope::UNBOUNDED
    };
    let stopped = engine(resource).read_structure(input, &Cancellation::new());
    assert!(matches!(
        stopped,
        Err(Unstructured::Stopped(Stop::BudgetExhausted(_)))
    ));
}

/// INVARIANT: the checker refuses every strategy that differs from an
/// accepted one in one field, and never searches for a better choice.
#[test]
fn a_corrupted_strategy_is_refused() {
    let relations = [ternary(&[&[0, 1, 0], &[0, 1, 1], &[0, 1, 2]])];
    let structure = read(alternating(&relations));
    let accepted = settled(&structure)[0].strategy.clone();
    assert!(!accepted.holds);
    let check = |strategy: &Strategy, sentence| match open()
        .verify_sentence(&structure, sentence, strategy)
    {
        Err(Unsettled::Fault(fault)) => fault,
        other => panic!("the strategy was not refused: {other:?}"),
    };
    let with = |change: &dyn Fn(&mut Strategy)| {
        let mut strategy = accepted.clone();
        change(&mut strategy);
        check(&strategy, 0)
    };
    let other = Digest::of(b"other");
    assert_eq!(
        with(&|it| it.law = 2),
        StrategyFault::Law {
            expected: 1,
            found: 2
        }
    );
    let fault = with(&|it| it.sentence = other);
    assert!(matches!(fault, StrategyFault::Sentence { found, .. } if found == other));
    let fault = StrategyFault::NoSentence { position: 1 };
    assert_eq!(check(&accepted, 1), fault);
    // The other value is not shown by the same choices.
    let fault = with(&|it| it.holds = true);
    assert_eq!(fault, StrategyFault::Refuted { formula: 0 });
    // x = 0 has the witness y = 1, so x = 0 does not falsify the sentence.
    let last = accepted.choices.len() - 1;
    let fault = with(&|it| it.choices[last] = 0);
    assert_eq!(fault, StrategyFault::Refuted { formula: 0 });
    let fault = with(&|it| it.choices[last] = 3);
    let expected = StrategyFault::Choice {
        formula: 3,
        choice: 3,
    };
    assert_eq!(fault, expected);
    let fault = with(&|it| it.choices = it.choices[1..].into());
    assert_eq!(fault, StrategyFault::Unanswered { formula: 1 });
    let fault = with(&|it| {
        let more = [&[0], &*it.choices].concat();
        it.choices = more.into();
    });
    assert_eq!(fault, StrategyFault::Unused { choices: 1 });
}

/// INVARIANT: no ceiling on steps below the whole work gives a value for the
/// sentence in progress, and the values before it stay. A cancelled run is
/// another stop.
#[test]
fn a_stop_is_neither_value_and_keeps_the_earlier_ones() {
    let relations = [ternary(&[&[0, 1, 0], &[0, 1, 1], &[0, 1, 2]])];
    let mut input = alternating(&relations);
    input.sentences = &[3, 3];
    let structure = read(input);
    let engine = open();
    let run = |resource: &ResourceEnvelope, cancellation: &Cancellation| {
        engine.evaluate_sentences(&structure, resource, cancellation)
    };
    let whole = run(&ResourceEnvelope::UNBOUNDED, &Cancellation::new());
    let (total, memory) = (whole.spend.total(), whole.peak);
    let mut kept = [0_u64; 2];
    for steps in 0..total {
        let resource = ResourceEnvelope {
            steps,
            ..ResourceEnvelope::UNBOUNDED
        };
        let report = run(&resource, &Cancellation::new());
        assert!(matches!(
            report.evaluation,
            Ending::Stopped(Stop::BudgetExhausted(bound)) if bound.name == "steps"
        ));
        assert_eq!(report.completeness, Completeness::Incomplete);
        assert_eq!(report.settled[..], whole.settled[..report.settled.len()]);
        kept[report.settled.len()] += 1;
    }
    assert!(kept.iter().all(|&runs| runs > 0));
    let exact = ResourceEnvelope {
        steps: total,
        memory: memory.of(crate::Quantity::Memory),
        proof_bytes: memory.of(crate::Quantity::ProofBytes),
        ..ResourceEnvelope::UNBOUNDED
    };
    assert_eq!(
        run(&exact, &Cancellation::new()).evaluation,
        Ending::Completed
    );
    for less in [
        ResourceEnvelope {
            memory: exact.memory - 1,
            ..exact
        },
        ResourceEnvelope {
            proof_bytes: exact.proof_bytes - 1,
            ..exact
        },
    ] {
        let ending = run(&less, &Cancellation::new()).evaluation;
        assert!(matches!(ending, Ending::Stopped(Stop::BudgetExhausted(_))));
    }
    let cancelled = Cancellation::new();
    cancelled.cancel();
    let report = run(&ResourceEnvelope::UNBOUNDED, &cancelled);
    assert_eq!(report.evaluation, Ending::Stopped(Stop::Cancelled));
    assert_eq!(report.settled, [] as [Settled; 0]);
}

/// BOUNDARY: the ceilings bound the size of an input, the tree of a formula
/// that shares its parts included, and a request broader than the grant is
/// refused.
#[test]
fn the_size_of_an_input_is_bounded() {
    // Each formula uses the one before it twice, so the tree doubles.
    let doubled: Vec<[u32; 2]> = (0..40).map(|part| [part, part]).collect();
    let mut formulas = vec![Formula::And(&[])];
    formulas.extend(doubled.iter().map(|parts| Formula::And(parts)));
    let input = FiniteInput {
        formulas: &formulas,
        sentences: &[40],
        ..FiniteInput::default()
    };
    let small = ResourceEnvelope {
        expanded_occurrences: 1000,
        ..ResourceEnvelope::UNBOUNDED
    };
    let ceiling = |resource| match engine(resource).read_structure(input, &Cancellation::new()) {
        Err(Unstructured::Faults(faults)) => {
            assert_eq!(faults[0].cause(), &FiniteFault::CeilingReached);
            faults[0].bound().map(|bound| (bound.name, bound.observed))
        }
        other => panic!("the input was admitted: {other:?}"),
    };
    assert_eq!(ceiling(small), Some(("expanded_occurrences", 1001)));
    let short = ResourceEnvelope {
        source_units: 121,
        ..ResourceEnvelope::UNBOUNDED
    };
    assert_eq!(ceiling(short), Some(("source_units", 122)));

    let structure = read(FiniteInput {
        sentences: &[1],
        ..input
    });
    assert_eq!(
        (structure.source_units(), structure.expanded_occurrences()),
        (122, 3)
    );
    let narrow = ResourceEnvelope {
        expanded_occurrences: 2,
        ..ResourceEnvelope::UNBOUNDED
    };
    for (engine, resource) in [
        (open(), narrow),
        (engine(small), ResourceEnvelope::UNBOUNDED),
    ] {
        let report = engine.evaluate_sentences(&structure, &resource, &Cancellation::new());
        assert_eq!(report.evaluation, Ending::Inapplicable);
        assert!(matches!(report.input, Input::Invalid(_)));
        assert_eq!(report.spend.total(), 0);
    }
}

/// The value of a formula by its truth conditions alone, with no early exit.
fn truth(structure: &Structure<'_>, at: u32, assigned: &mut [u32]) -> bool {
    let element = |argument, assigned: &[u32]| match argument {
        V(at) => assigned[at as usize],
        N(at) => structure.input().names[at as usize].denotes.unwrap(),
    };
    match structure.input().formulas[at as usize] {
        Formula::Atom {
            relation,
            arguments,
        } => {
            let tuple: Vec<u32> = arguments.iter().map(|&it| element(it, assigned)).collect();
            let rows = structure.input().relations[relation as usize].extension;
            rows.unwrap().contains(&&tuple[..])
        }
        Formula::Equal(first, second) => element(first, assigned) == element(second, assigned),
        Formula::Not(part) => !truth(structure, part, assigned),
        Formula::And(parts) => {
            let values: Vec<_> = parts
                .iter()
                .map(|&it| truth(structure, it, assigned))
                .collect();
            values.iter().all(|&value| value)
        }
        Formula::Or(parts) => {
            let values: Vec<_> = parts
                .iter()
                .map(|&it| truth(structure, it, assigned))
                .collect();
            values.iter().any(|&value| value)
        }
        Formula::Implies(first, second) => {
            !truth(structure, first, assigned) | truth(structure, second, assigned)
        }
        Formula::Iff(first, second) => {
            truth(structure, first, assigned) == truth(structure, second, assigned)
        }
        Formula::ForAll { variable, body } | Formula::Exists { variable, body } => {
            let outer = assigned[variable as usize];
            let mut values = Vec::new();
            for element in 0..structure.range(variable) {
                assigned[variable as usize] = element;
                values.push(truth(structure, body, assigned));
            }
            assigned[variable as usize] = outer;
            match structure.input().formulas[at as usize] {
                Formula::ForAll { .. } => values.iter().all(|&value| value),
                _ => values.iter().any(|&value| value),
            }
        }
    }
}

/// Atoms over the pairs, then a formula of a generated kind for each list,
/// then a quantifier for each variable. Each draws on the formulas before it.
fn generated<'a>(
    pairs: &'a [[Argument; 2]],
    lists: &'a [Vec<u32>],
    next: &mut impl FnMut(u32) -> u32,
) -> Vec<Formula<'a>> {
    let mut formulas: Vec<Formula<'_>> = Vec::new();
    for pair in pairs {
        formulas.push(match next(4) {
            0 => Formula::Equal(pair[0], pair[1]),
            _ => Formula::Atom {
                relation: 0,
                arguments: pair,
            },
        });
    }
    for (list, at) in lists.iter().zip(4_u32..) {
        let (body, second, variable) = (next(at), next(at), next(3));
        formulas.push(match next(9) {
            0 => Formula::Not(body),
            1 => Formula::And(list),
            2 => Formula::Or(list),
            3 => Formula::Implies(body, second),
            4 => Formula::Iff(body, second),
            5 | 6 => Formula::ForAll { variable, body },
            _ => Formula::Exists { variable, body },
        });
    }
    // Close the last formula over every variable.
    for (at, variable) in (15..18).zip(0..) {
        formulas.push(match next(2) {
            0 => Formula::ForAll { variable, body: at },
            _ => Formula::Exists { variable, body: at },
        });
    }
    formulas
}

/// INVARIANT: on generated sentences of every connective, with nested and
/// repeated quantifiers, the checked value is that of the truth conditions,
/// and the same choices never show the other value.
#[test]
fn generated_sentences_have_the_value_of_their_truth_conditions() {
    let mut state = 0x9e37_79b9_u32;
    let mut next = |below: u32| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state % below
    };
    let rows: [&[u32]; 9] = [
        &[0, 0],
        &[0, 1],
        &[0, 2],
        &[1, 0],
        &[1, 1],
        &[1, 2],
        &[2, 0],
        &[2, 1],
        &[2, 2],
    ];
    let names = [Name {
        name: "a",
        sort: 0,
        denotes: Some(2),
    }];
    let mut seen = [0_u32; 2];
    for _ in 0..400 {
        let chosen: Vec<&[u32]> = rows.iter().copied().filter(|_| next(2) == 0).collect();
        let relations = [Relation {
            name: "r",
            arguments: &[0, 0],
            extension: Some(&chosen),
        }];
        let mut argument = || match next(4) {
            3 => N(0),
            at => V(at),
        };
        let pairs: Vec<_> = (0..4).map(|_| [argument(), argument()]).collect();
        let lists: Vec<Vec<u32>> = (0..12)
            .map(|at| (0..next(4)).map(|_| next(4 + at)).collect())
            .collect();
        let formulas = generated(&pairs, &lists, &mut next);
        let structure = read(FiniteInput {
            carriers: THINGS,
            names: &names,
            relations: &relations,
            variables: XYZ,
            formulas: &formulas,
            sentences: &[18],
            ..FiniteInput::default()
        });
        let [sentence] = &settled(&structure)[..] else {
            panic!("there is one sentence");
        };
        let expected = truth(&structure, 18, &mut [0; 3]);
        assert_eq!(sentence.valuation.holds(), expected, "{formulas:?}");
        seen[usize::from(expected)] += 1;
        let mut opposite = sentence.strategy.clone();
        opposite.holds = !expected;
        assert!(open().verify_sentence(&structure, 0, &opposite).is_err());
        // The decisive formula has the stated value under the assignment.
        let mut assigned = [0; 3];
        for binding in sentence.valuation.assignment() {
            assigned[binding.variable as usize] = binding.element;
        }
        let decisive = truth(&structure, sentence.valuation.decisive(), &mut assigned);
        assert_eq!(decisive, sentence.valuation.value());
    }
    assert!(seen.iter().all(|&count| count > 50), "{seen:?}");
}
