// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Exact decimal magnitudes and the two IEEE formats.

use core::cmp::Ordering;

use crate::{Data, Datatype as D, Unread, Value};

impl Value<'static> {
    /// The integer zero, equal to any decimal denoting zero.
    pub const INTEGER_ZERO: Self = Self(Data::Number(Decimal {
        negative: false,
        whole: "",
        fraction: "",
    }));

    /// The integer one, equal to any decimal denoting one.
    pub const INTEGER_ONE: Self = Self(Data::Number(Decimal {
        negative: false,
        whole: "1",
        fraction: "",
    }));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Decimal<'a> {
    negative: bool,
    whole: &'a str,
    fraction: &'a str,
}

impl<'a> Decimal<'a> {
    pub(super) fn read(text: &'a str, point: bool) -> Result<Self, Unread> {
        let magnitude = text.strip_prefix(['-', '+']).unwrap_or(text);
        let (whole, fraction) = match magnitude.split_once('.') {
            Some(parts) if point => parts,
            Some(_) => return Err(Unread::IllTyped),
            None => (magnitude, ""),
        };
        let mut digits = whole.bytes().chain(fraction.bytes());
        if (whole.is_empty() && fraction.is_empty()) || !digits.all(|c| c.is_ascii_digit()) {
            return Err(Unread::IllTyped);
        }
        let whole = whole.trim_start_matches('0');
        let fraction = fraction.trim_end_matches('0');
        Ok(Self {
            negative: text.starts_with('-') && !(whole.is_empty() && fraction.is_empty()),
            whole,
            fraction,
        })
    }

    pub(super) fn member(self, datatype: D) -> bool {
        if datatype == D::Decimal {
            return true;
        }
        if !self.fraction.is_empty() {
            return false;
        }
        match datatype {
            D::Integer => true,
            D::NonNegativeInteger => !self.negative,
            D::PositiveInteger => !self.negative && !self.whole.is_empty(),
            D::NegativeInteger => self.negative,
            D::NonPositiveInteger => self.negative || self.whole.is_empty(),
            D::Long => self.signed(63),
            D::Int => self.signed(31),
            D::Short => self.signed(15),
            D::Byte => self.signed(7),
            D::UnsignedLong => self.unsigned(u64::MAX),
            D::UnsignedInt => self.unsigned(u32::MAX.into()),
            D::UnsignedShort => self.unsigned(u16::MAX.into()),
            D::UnsignedByte => self.unsigned(u8::MAX.into()),
            _ => false,
        }
    }

    fn signed(self, bits: u32) -> bool {
        self.fits((1_u64 << bits) - u64::from(!self.negative))
    }

    fn unsigned(self, bound: u64) -> bool {
        !self.negative && self.fits(bound)
    }

    fn fits(self, bound: u64) -> bool {
        self.whole.is_empty() || self.whole.parse::<u64>().is_ok_and(|n| n <= bound)
    }
}

impl Decimal<'_> {
    /// The order of the magnitudes, without the signs. Leading zeros of the
    /// whole parts and trailing zeros of the fractions are already gone.
    fn magnitude(self, other: Self) -> Ordering {
        let whole = self.whole.len().cmp(&other.whole.len());
        whole
            .then_with(|| self.whole.cmp(other.whole))
            .then_with(|| self.fraction.cmp(other.fraction))
    }

    fn order(self, other: Self) -> Ordering {
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => self.magnitude(other),
            (true, true) => other.magnitude(self),
        }
    }
}

/// A number, for comparisons under the promotions of `XPath`.
///
/// Its order is not that of [`Value`], which tells the floating zeros apart
/// and orders values only for storage.
#[derive(Debug, Clone, Copy)]
pub struct Number<'a> {
    lexical: &'a str,
    exact: Option<Decimal<'a>>,
    single: bool,
}

impl<'a> Number<'a> {
    /// Reads a lexical form of a numeric datatype, or returns `None` for a
    /// datatype that is not numeric.
    ///
    /// # Errors
    ///
    /// Returns [`Unread::IllTyped`] for an invalid lexical form.
    pub fn read(datatype: D, lexical: &'a str) -> Result<Option<Self>, Unread> {
        if !datatype.is_numeric() {
            return Ok(None);
        }
        let exact = match Value::read(datatype, lexical)?.0 {
            Data::Number(decimal) => Some(decimal),
            _ => None,
        };
        Ok(Some(Self {
            lexical,
            exact,
            single: datatype == D::Float,
        }))
    }

    /// The order of two numbers. Two decimals compare exactly at any size. A
    /// decimal beside a float or a double takes the nearest value of that
    /// format, and a float beside a double becomes a double. A comparison
    /// with a value that is not a number has no order.
    #[must_use]
    pub fn compare(&self, other: &Number<'_>) -> Option<Ordering> {
        if let (Some(left), Some(right)) = (self.exact, other.exact) {
            return Some(left.order(right));
        }
        let single =
            (self.single || self.exact.is_some()) && (other.single || other.exact.is_some());
        self.double(single)?.partial_cmp(&other.double(single)?)
    }

    /// The nearest double, by way of the nearest float when `single`.
    fn double(&self, single: bool) -> Option<f64> {
        if single || self.single {
            self.lexical.parse::<f32>().ok().map(f64::from)
        } else {
            self.lexical.parse().ok()
        }
    }

    /// The digits of a decimal and those of its fraction, without leading
    /// zeros of the whole part and trailing zeros of the fraction. A float
    /// and a double have no such count.
    #[must_use]
    pub fn digits(&self) -> Option<(usize, usize)> {
        let decimal = self.exact?;
        let fraction = decimal.fraction.len();
        Some((decimal.whole.len() + fraction, fraction))
    }
}

pub(super) fn floating(datatype: D, text: &str) -> Result<Data<'_>, Unread> {
    // Rust also accepts case variants and signed NaNs outside the XSD grammar.
    let special = matches!(text, "NaN" | "INF" | "+INF" | "-INF");
    if !special && text.contains(|c: char| c.is_ascii_alphabetic() && !matches!(c, 'E' | 'e')) {
        return Err(Unread::IllTyped);
    }
    if datatype == D::Float {
        let value = text.parse::<f32>().map_err(|_syntax| Unread::IllTyped)?;
        Ok(Data::Float(value.to_bits()))
    } else {
        let value = text.parse::<f64>().map_err(|_syntax| Unread::IllTyped)?;
        Ok(Data::Double(value.to_bits()))
    }
}
