// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measures what the engine asks of the allocator to prepare a small theory
//! and to investigate one question on it. The README states the question,
//! the operation and the conditions.

use std::collections::BTreeSet;
use std::fmt;
use std::io::Write;
use std::process::ExitCode;

use entailkit::{
    Cancellation, Engine, Envelopes, EpistemicEnvelope, Evaluation, Force, HandleError, HostGrant,
    Information, Literal, QueryRef, Rejection, Request, ResourceEnvelope, ScopeGrant, Selection,
    SourceRef, TermRef, TheoryDraft, TypeRef, ValueEnvelope, VariableRef,
};
use thin_rust_alloc_probe::{CountingAllocator, Measurement, WholeProcessWindow};

/// Counts every allocation of the process. A window reads the counts.
#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

/// The nodes of the chain. A chain has a first node and another last one.
const NODES: usize = 16;
const _: () = assert!(NODES >= 2);
/// The scope that holds every claim.
const SCOPE: &str = "survey";
/// Ceilings the theory does not reach.
const WIDE: ResourceEnvelope = ResourceEnvelope {
    source_units: 1 << 20,
    expanded_occurrences: 1 << 20,
    steps: 1 << 30,
    ..ResourceEnvelope::UNBOUNDED
};

/// Why a run prints no count.
enum Failure {
    /// The draft holds as many declarations as a handle can name.
    Draft(HandleError),
    /// The engine refused the theory.
    Refused(Rejection),
    /// The investigation did not support the question with a checked proof.
    Unanswered(Evaluation, Information),
    /// The window counted an allocation that neither call made.
    Stray,
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Draft(error) => write!(formatter, "the draft does not hold the theory: {error}"),
            Self::Refused(rejection) => write!(formatter, "the theory is refused: {rejection}"),
            Self::Unanswered(evaluation, information) => write!(
                formatter,
                "the investigation ended as {evaluation:?} and {information:?}, with no proof"
            ),
            Self::Stray => {
                formatter.write_str("the window counted an allocation that neither call made")
            }
        }
    }
}

impl From<HandleError> for Failure {
    fn from(error: HandleError) -> Self {
        Self::Draft(error)
    }
}

impl From<Rejection> for Failure {
    fn from(rejection: Rejection) -> Self {
        Self::Refused(rejection)
    }
}

/// What one run counted.
struct Counts {
    /// The steps of work the investigation reports.
    steps: u64,
    /// The call that prepares the theory.
    prepare: Measurement,
    /// The call that investigates the question.
    investigate: Measurement,
    /// The two calls together.
    both: Measurement,
}

/// Declares a symbol and states the term that is the symbol.
fn constant(draft: &mut TheoryDraft, name: &str, ty: TypeRef) -> Result<TermRef, HandleError> {
    let symbol = draft.symbol(name, ty)?;
    draft.constant(symbol)
}

/// Declares one variable over the nodes for each name. Returns the variables
/// and the terms that refer to them.
fn variables(
    draft: &mut TheoryDraft,
    names: &[&str],
    node: TypeRef,
) -> Result<(Vec<VariableRef>, Vec<TermRef>), HandleError> {
    let mut declared = Vec::new();
    let mut terms = Vec::new();
    for name in names {
        let variable = draft.variable(name, node)?;
        terms.push(draft.reference(variable)?);
        declared.push(variable);
    }
    Ok((declared, terms))
}

/// States the theory and its question. Each node of a chain has an `edge`
/// to the next, `path` is the closure of `edge`, and the question is
/// whether a path leads from the first node to the last.
///
/// ```text
/// path(X, Y) when edge(X, Y)
/// path(X, Z) when path(X, Y) and edge(Y, Z)
/// ```
fn chain() -> Result<(TheoryDraft, QueryRef), HandleError> {
    let mut draft = TheoryDraft::new();
    let sort = draft.sort("node")?;
    let node = draft.base(sort)?;
    let proposition = draft.prop()?;
    let property = draft.arrow(node, proposition)?;
    let relation = draft.arrow(node, property)?;
    let edge = constant(&mut draft, "edge", relation)?;
    let path = constant(&mut draft, "path", relation)?;
    let scope = draft.scope(SCOPE)?;
    let mut nodes = Vec::with_capacity(NODES);
    for number in 0..NODES {
        nodes.push(constant(&mut draft, &format!("node{number}"), node)?);
    }
    for step in nodes.windows(2) {
        let stated = Literal::positive(draft.apply(edge, step)?);
        draft.claim(stated, scope, Force::Asserted, SourceRef::new("chain"))?;
    }
    let (bound, x) = variables(&mut draft, &["x", "y"], node)?;
    let body = [Literal::positive(draft.apply(edge, &[x[0], x[1]])?)];
    let head = Literal::positive(draft.apply(path, &[x[0], x[1]])?);
    draft.rule(&bound, &body, head)?;
    let (bound, x) = variables(&mut draft, &["x", "y", "z"], node)?;
    let body = [
        Literal::positive(draft.apply(path, &[x[0], x[1]])?),
        Literal::positive(draft.apply(edge, &[x[1], x[2]])?),
    ];
    let head = Literal::positive(draft.apply(path, &[x[0], x[2]])?);
    draft.rule(&bound, &body, head)?;
    let goal = draft.apply(path, &[nodes[0], nodes[NODES - 1]])?;
    let question = draft.query(goal)?;
    Ok((draft, question))
}

/// The request that asks the question in the scope of the claims.
fn request(question: QueryRef) -> Request {
    Request {
        question,
        scope: SCOPE.into(),
        contract: Selection::signed_rules(),
        envelopes: Envelopes {
            resource: WIDE,
            epistemic: EpistemicEnvelope {
                scopes: BTreeSet::from([SCOPE.into()]),
            },
            value: ValueEnvelope::default(),
        },
    }
}

/// Prepares the theory and investigates the question inside one window.
///
/// The draft, the engine, the request and the cancellation are the inputs
/// of a host, so they exist before the window opens. The process has one
/// thread, so the window over the whole process reads this thread alone.
fn measure() -> Result<Counts, Failure> {
    let (draft, question) = chain()?;
    let engine = Engine::new(HostGrant {
        resource: WIDE,
        scopes: ScopeGrant::Any,
    });
    let selection = Selection::signed_rules();
    let request = request(question);
    let cancellation = Cancellation::new();

    let window = WholeProcessWindow::open();
    let (theory, prepare) = window.metered(|| engine.prepare(&draft, &selection));
    let theory = theory?;
    let (report, investigate) =
        window.metered(|| engine.investigate(&theory, &request, &cancellation));
    let both = window.close();

    // The line for both calls is the count of the two calls and of nothing
    // else only when the window counted nothing between them.
    let apart = (
        prepare.allocations + investigate.allocations,
        prepare.requested_bytes + investigate.requested_bytes,
    );
    if apart != (both.allocations, both.requested_bytes) {
        return Err(Failure::Stray);
    }
    match (report.attempt, &report.proof) {
        (Some(attempt), Some(_)) if report.information == Information::Supported => Ok(Counts {
            steps: attempt.work.steps,
            prepare,
            investigate,
            both,
        }),
        _ => Err(Failure::Unanswered(report.evaluation, report.information)),
    }
}

/// The lines of a run: the theory and the outcome, then the counts of each
/// call and of both.
fn lines(counts: &Counts) -> String {
    format!(
        "chain of {NODES} nodes, {} claims and 2 rules: the path from the first node to the \
         last is supported in {} steps\n\
         prepare      {}\n\
         investigate  {}\n\
         both         {}\n",
        NODES - 1,
        counts.steps,
        counts.prepare,
        counts.investigate,
        counts.both,
    )
}

/// Writes the lines of a run to standard output, or the failure to standard
/// error.
#[expect(
    clippy::disallowed_methods,
    reason = "the binary owns the process streams; the repository has no console"
)]
fn emit(outcome: &Result<Counts, Failure>) -> ExitCode {
    let written = match outcome {
        Ok(counts) => std::io::stdout().write_all(lines(counts).as_bytes()),
        Err(failure) => std::io::stderr().write_all(format!("{failure}\n").as_bytes()),
    };
    match (outcome, written) {
        (Ok(_), Ok(())) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

fn main() -> ExitCode {
    emit(&measure())
}
