// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. <paudley@blackcatinformatics.ca>
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Datatype identity and membership for OWL 2, and the evaluation of
//! first-order sentences in a finite structure.
//!
//! [`Value`] has a total order for storage. Two values compare equal exactly
//! when they are identical in the datatype map. This order says nothing
//! about a facet, a comparison in a query or the identity of an RDF term.
//! The two floating zeros and the offsets of time instants matter here.
//!
//! [`evaluate`] proposes the truth value of a sentence with the choices that
//! show it. The kernel checks them.

#![no_std]

extern crate alloc;

mod finite;
mod grouping;
mod numbers;
mod temporal;
mod text;

#[cfg(test)]
mod tests;

use alloc::borrow::Cow;
use numbers::Decimal;
use temporal::{DateTime, Duration};

pub use finite::evaluate;
pub use grouping::representatives;
pub use numbers::Number;

/// The rule vocabulary used by the D profile.
pub const PROFILES: &str = "https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/";
/// The specification of value identity.
pub const SYNTAX: &str = "https://www.w3.org/TR/2012/REC-owl2-syntax-20121211/";

macro_rules! xsd {
    ($name:literal) => {
        concat!("http://www.w3.org/2001/XMLSchema#", $name)
    };
}

macro_rules! datatypes {
    ($($variant:ident => $iri:expr),+ $(,)?) => {
        /// A datatype supported in OWL 2 RL, section 4.2.1.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Datatype {
            $(
                #[doc = concat!("<", $iri, ">")]
                $variant,
            )+
        }

        impl Datatype {
            /// The vocabulary of the premise-free rule `dt-type1`.
            pub const ALL: [Self; 32] = [$(Self::$variant),+];

            /// The full datatype IRI.
            #[must_use]
            pub const fn iri(self) -> &'static str {
                match self {
                    $(Self::$variant => $iri),+
                }
            }

            /// Resolves a datatype IRI in the supported vocabulary.
            #[must_use]
            pub fn named(iri: &str) -> Option<Self> {
                Self::ALL.into_iter().find(|datatype| datatype.iri() == iri)
            }
        }
    };
}

// This table adapts the supported datatype list of PurRDF and includes
// material derived from OWL 2 Profiles, section 4.2.1.
// https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/
// Copyright © 2012 W3C® (MIT, ERCIM, Keio), All Rights Reserved.
// https://www.w3.org/copyright/software-license-2023/
// The package ships the license as LICENSE-W3C.
datatypes! {
    PlainLiteral => "http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral",
    XmlLiteral => "http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral",
    Literal => "http://www.w3.org/2000/01/rdf-schema#Literal",
    Decimal => xsd!("decimal"),
    Integer => xsd!("integer"),
    NonNegativeInteger => xsd!("nonNegativeInteger"),
    NonPositiveInteger => xsd!("nonPositiveInteger"),
    PositiveInteger => xsd!("positiveInteger"),
    NegativeInteger => xsd!("negativeInteger"),
    Long => xsd!("long"),
    Int => xsd!("int"),
    Short => xsd!("short"),
    Byte => xsd!("byte"),
    UnsignedLong => xsd!("unsignedLong"),
    UnsignedInt => xsd!("unsignedInt"),
    UnsignedShort => xsd!("unsignedShort"),
    UnsignedByte => xsd!("unsignedByte"),
    Float => xsd!("float"),
    Double => xsd!("double"),
    String => xsd!("string"),
    NormalizedString => xsd!("normalizedString"),
    Token => xsd!("token"),
    Language => xsd!("language"),
    Name => xsd!("Name"),
    NcName => xsd!("NCName"),
    NmToken => xsd!("NMTOKEN"),
    Boolean => xsd!("boolean"),
    HexBinary => xsd!("hexBinary"),
    Base64Binary => xsd!("base64Binary"),
    AnyUri => xsd!("anyURI"),
    DateTime => xsd!("dateTime"),
    DateTimeStamp => xsd!("dateTimeStamp"),
}

impl Datatype {
    /// Whether the values are floats or doubles.
    #[must_use]
    pub const fn is_floating(self) -> bool {
        matches!(self, Self::Float | Self::Double)
    }

    /// Whether the values are decimals, floats or doubles.
    #[must_use]
    pub const fn is_numeric(self) -> bool {
        self.is_floating()
            || matches!(
                self,
                Self::Decimal
                    | Self::Integer
                    | Self::NonNegativeInteger
                    | Self::NonPositiveInteger
                    | Self::PositiveInteger
                    | Self::NegativeInteger
                    | Self::Long
                    | Self::Int
                    | Self::Short
                    | Self::Byte
                    | Self::UnsignedLong
                    | Self::UnsignedInt
                    | Self::UnsignedShort
                    | Self::UnsignedByte
            )
    }

    /// Bytes to reserve before [reading a value](Value::read) of this
    /// datatype from `lexical`. The value retains this much storage besides
    /// itself on success. A failed read retains none.
    #[must_use]
    pub fn value_bytes(self, lexical: &str) -> u64 {
        match self {
            Self::HexBinary => lexical.len() as u64,
            Self::Base64Binary if lexical.contains(' ') => lexical.len() as u64,
            _ => 0,
        }
    }

    /// The finite domain over which the D profile tests this datatype.
    /// It considers only direct untagged literal objects of the input.
    #[must_use]
    pub const fn restriction(self) -> &'static str {
        match self {
            Self::PlainLiteral => "untagged strings only",
            Self::XmlLiteral => "datatype declaration only",
            Self::Literal => "all admitted values, no lexical mapping",
            Self::Name | Self::NcName | Self::NmToken => "ASCII names only",
            Self::DateTime | Self::DateTimeStamp => "four unsigned year digits",
            _ => "admitted literal objects only",
        }
    }
}

/// Why a lexical form supplied no value. Neither case proves a difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// The form is outside the lexical space of its declared datatype.
    IllTyped,
    /// The form needs a decision outside the admitted fragment.
    Restricted,
}

impl thin_rust_error::StructuredError for Unread {
    thin_rust_error::error_visit! {
        IllTyped => "datatype-ill-typed" {},
        Restricted => "datatype-restricted" {},
    }
}

/// A value, independent of the spelling or the term that supplied it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Value<'a>(Data<'a>);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Data<'a> {
    Number(Decimal<'a>),
    Float(u32),
    Double(u64),
    Text(&'a str),
    Boolean(bool),
    Hex(Cow<'a, str>),
    Base64(Cow<'a, str>),
    Uri(&'a str),
    Time(DateTime<'a>),
    Duration(Duration<'a>),
}

impl<'a> Value<'a> {
    /// Reads one lexical form. [The datatype](Datatype::value_bytes)
    /// states how much storage to reserve. The caller retains the original term.
    /// The spelling must already belong to the lexical space. Characters
    /// follow XML 1.0, fifth edition, as required by OWL 2.
    ///
    /// # Errors
    ///
    /// Returns [`Unread::IllTyped`] for an invalid lexical form and
    /// [`Unread::Restricted`] for a decision outside the fragment.
    pub fn read(datatype: Datatype, lexical: &'a str) -> Result<Self, Unread> {
        use Datatype as D;
        // An RDF term already carries the lexical form. XML document
        // whitespace processing precedes that boundary.
        if !lexical.chars().all(text::xml_char) {
            return Err(Unread::IllTyped);
        }
        let data = match datatype {
            D::Literal | D::XmlLiteral => return Err(Unread::Restricted),
            D::Float | D::Double => numbers::floating(datatype, lexical)?,
            D::Boolean => Data::Boolean(match lexical {
                "0" | "false" => false,
                "1" | "true" => true,
                _ => return Err(Unread::IllTyped),
            }),
            D::HexBinary => Data::Hex(text::hex(lexical)?),
            D::Base64Binary => Data::Base64(text::base64(lexical)?),
            D::AnyUri => Data::Uri(lexical),
            D::DateTime | D::DateTimeStamp => Data::Time(DateTime::read(lexical)?),
            D::String
            | D::NormalizedString
            | D::PlainLiteral
            | D::Token
            | D::NmToken
            | D::Name
            | D::NcName
            | D::Language => Data::Text(text::read(datatype, lexical)?),
            _ => Data::Number(Decimal::read(lexical, datatype == D::Decimal)?),
        };
        let value = Self(data);
        match value.member(datatype) {
            Some(true) => Ok(value),
            Some(false) => Err(Unread::IllTyped),
            None => Err(Unread::Restricted),
        }
    }

    /// Reads an XML Schema duration as months and seconds with an exact
    /// fractional part. Durations lie outside the OWL 2 RL vocabulary.
    ///
    /// # Errors
    ///
    /// Returns [`Unread::IllTyped`] for a malformed duration or
    /// [`Unread::Restricted`] when its months or seconds exceed the range.
    pub fn duration(lexical: &'a str) -> Result<Self, Unread> {
        let duration = Duration::read(lexical)?;
        Ok(Self(Data::Duration(duration)))
    }

    /// Tests the value space, independently of the original lexical form.
    /// A negative answer witnesses `dt-not-type` only together with a type
    /// assertion. An unresolved test returns `None`.
    #[must_use]
    pub fn member(&self, datatype: Datatype) -> Option<bool> {
        use Datatype as D;
        if datatype == D::Literal {
            return Some(true);
        }
        Some(match &self.0 {
            Data::Number(number) => number.member(datatype),
            Data::Float(_) => datatype == D::Float,
            Data::Double(_) => datatype == D::Double,
            Data::Text(value) => return text::member(value, datatype),
            Data::Boolean(_) => datatype == D::Boolean,
            Data::Hex(_) => datatype == D::HexBinary,
            Data::Base64(_) => datatype == D::Base64Binary,
            Data::Uri(_) => datatype == D::AnyUri,
            Data::Time(value) => {
                datatype == D::DateTime || (datatype == D::DateTimeStamp && value.zoned())
            }
            Data::Duration(_) => false,
        })
    }
}
