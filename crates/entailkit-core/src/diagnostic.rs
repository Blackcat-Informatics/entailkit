// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Diagnostics that name their kind, source path, bound and cause.

use alloc::vec::Vec;
use core::fmt;

use thin_rust_error::{ErrorValue, StructuredError};

/// The class of a diagnostic.
///
/// A host branches on the kind and never parses text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// The input is not well formed under its own declarations.
    InvalidInput,
    /// The input is well formed and asks for something no registered
    /// implementation provides.
    Unsupported,
    /// The request asks for more than its grant permits.
    Refused,
    /// A declared ceiling was reached.
    LimitExceeded,
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidInput => "invalid input",
            Self::Unsupported => "unsupported",
            Self::Refused => "refused",
            Self::LimitExceeded => "limit exceeded",
        })
    }
}

/// One step of a [`SourcePath`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Segment {
    /// A named field of a declaration.
    Field(&'static str),
    /// A position in an ordered list.
    Index(u32),
}

/// A length or a position as a diagnostic states it. One that 32 bits do not
/// hold is stated as the greatest number that they do.
#[must_use]
pub fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

/// The location of a declaration within the caller's input.
///
/// A path names positions the caller chose, such as the third rule or the
/// second operand. It never names an arena index.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourcePath(Vec<Segment>);

impl SourcePath {
    /// The path of the whole input.
    #[must_use]
    pub const fn root() -> Self {
        Self(Vec::new())
    }

    /// This path extended by a named field.
    #[must_use]
    pub fn field(mut self, name: &'static str) -> Self {
        self.0.push(Segment::Field(name));
        self
    }

    /// This path extended by a list position.
    #[must_use]
    pub fn index(mut self, position: u32) -> Self {
        self.0.push(Segment::Index(position));
        self
    }

    /// Makes room for more segments under the account that holds the path.
    /// The old and new lists both count until the segments have moved.
    ///
    /// # Errors
    ///
    /// Returns the stop of the account on refusal.
    pub fn grow<A: crate::Account + ?Sized>(
        &mut self,
        more: usize,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        crate::grow(&mut self.0, more, account)
    }

    /// The bytes held by the list of path segments.
    #[must_use]
    pub const fn memory(&self) -> u64 {
        crate::bytes_of::<Segment>(self.0.capacity())
    }

    /// The steps of the path, outermost first.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.0
    }
}

impl fmt::Display for SourcePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return formatter.write_str("input");
        }
        for (position, segment) in self.0.iter().enumerate() {
            match segment {
                Segment::Field(name) if position == 0 => formatter.write_str(name)?,
                Segment::Field(name) => write!(formatter, ".{name}")?,
                Segment::Index(index) => write!(formatter, "[{index}]")?,
            }
        }
        Ok(())
    }
}

/// A named ceiling and the value that met it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bound {
    /// The name of the ceiling.
    pub name: &'static str,
    /// The largest admitted value.
    pub limit: u64,
    /// The value that was observed or requested.
    pub observed: u64,
}

impl fmt::Display for Bound {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {} against a limit of {}",
            self.name, self.observed, self.limit
        )
    }
}

/// A failure with its kind, source path, relevant bound and typed cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic<C> {
    kind: Kind,
    path: SourcePath,
    bound: Option<Bound>,
    cause: C,
}

impl<C> Diagnostic<C> {
    /// Creates a diagnostic with no bound.
    #[must_use]
    pub const fn new(kind: Kind, path: SourcePath, cause: C) -> Self {
        Self {
            kind,
            path,
            bound: None,
            cause,
        }
    }

    /// Records the bound that this diagnostic concerns.
    #[must_use]
    pub fn with_bound(mut self, bound: Bound) -> Self {
        self.bound = Some(bound);
        self
    }

    /// The class of the failure.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// Where in the caller's input the failure lies.
    #[must_use]
    pub const fn path(&self) -> &SourcePath {
        &self.path
    }

    /// The ceiling the failure concerns, when it concerns one.
    #[must_use]
    pub const fn bound(&self) -> Option<Bound> {
        self.bound
    }

    /// The typed cause.
    #[must_use]
    pub const fn cause(&self) -> &C {
        &self.cause
    }

    /// Converts the cause and keeps the kind, path and bound.
    #[must_use]
    pub fn map_cause<D>(self, convert: impl FnOnce(C) -> D) -> Diagnostic<D> {
        Diagnostic {
            kind: self.kind,
            path: self.path,
            bound: self.bound,
            cause: convert(self.cause),
        }
    }
}

impl<C: fmt::Display> fmt::Display for Diagnostic<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at {}: {}", self.kind, self.path, self.cause)?;
        match &self.bound {
            Some(bound) => write!(formatter, " ({bound})"),
            None => Ok(()),
        }
    }
}

impl<C: fmt::Debug + fmt::Display> core::error::Error for Diagnostic<C> {}

impl Kind {
    /// The stable code that a structured error reports for the kind.
    const fn code(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid-input",
            Self::Unsupported => "unsupported",
            Self::Refused => "refused",
            Self::LimitExceeded => "limit-exceeded",
        }
    }
}

impl Segment {
    /// The value that a structured error reports for the step: a code for
    /// a field and an unsigned integer for a position.
    fn value(self) -> ErrorValue<'static> {
        match self {
            Self::Field(name) => ErrorValue::Code(name),
            Self::Index(position) => ErrorValue::Unsigned(u128::from(position)),
        }
    }
}

impl StructuredError for Bound {
    thin_rust_error::error_visit! {
        @record self { name, limit, observed } => "bound" {
            "name" => Code(self.name),
            "limit" => Unsigned(u128::from(self.limit)),
            "observed" => Unsigned(u128::from(self.observed)),
        }
    }
}

impl<C: StructuredError> StructuredError for Diagnostic<C> {
    thin_rust_error::error_visit! {
        @record self { kind, path, bound, cause } => "diagnostic" {
            "kind" => Code(self.kind.code()),
            "path" => List(self.path.segments().iter().map(|segment| segment.value())),
            "bound" => Value(
                self.bound.as_ref().map_or(ErrorValue::Absent, |bound| ErrorValue::Record(bound))
            ),
            "cause" => Cause(&self.cause),
        }
    }
}
