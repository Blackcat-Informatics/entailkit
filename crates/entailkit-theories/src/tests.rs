// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Value decisions at the boundary with OWL 2 RL.

use core::cmp::Ordering;

use crate::{Datatype as D, Number, Unread, Value, representatives};

fn read(datatype: D, text: &str) -> Value<'_> {
    Value::read(datatype, text).expect("a value")
}

#[test]
fn identity_is_neither_numeric_promotion_nor_facet_equality() {
    let values = [
        read(D::Decimal, "1"),
        read(D::Float, "1"),
        read(D::Double, "1"),
        read(D::Integer, "+01"),
        read(D::Float, "-0.0"),
        read(D::Float, "+0"),
        read(D::Double, "-0"),
        read(D::Double, "0E0"),
        read(D::Double, "NaN"),
        read(D::Float, "NaN"),
        read(D::Double, "NaN"),
        read(D::Boolean, "1"),
        read(D::Double, "1.0"),
    ];
    assert_eq!(
        representatives(&values, || Ok::<_, ()>(())).unwrap(),
        [0, 1, 2, 0, 4, 5, 6, 7, 8, 9, 8, 11, 2]
    );
    let mut left = 3_u8;
    let interrupted = representatives(&values, || {
        left = left.checked_sub(1).ok_or("cancelled")?;
        Ok(())
    });
    assert_eq!(interrupted, Err("cancelled"));
    for (index, datatype) in [D::Decimal, D::Float, D::Double].into_iter().enumerate() {
        for (other, value) in values[..3].iter().enumerate() {
            assert_eq!(value.member(datatype), Some(index == other));
        }
    }
    assert_ne!(values[0], values[1]);
    assert_ne!(values[0], values[2]);
    assert_ne!(values[1], values[2]);
    assert_eq!(read(D::Integer, "1"), read(D::Decimal, "1.0"));
    assert_eq!(values[2], values[12]);
    assert_eq!(read(D::Float, "+INF"), read(D::Float, "1e100"));
    assert_ne!(read(D::Double, "-INF"), read(D::Double, "INF"));
    assert_eq!(Value::read(D::Double, "nan"), Err(Unread::IllTyped));
}

#[test]
fn integer_membership_uses_the_exact_value() {
    let value = read(D::Decimal, "127.00");
    assert_eq!(value.member(D::Byte), Some(true));
    assert_eq!(read(D::Integer, "128").member(D::Byte), Some(false));
    assert_eq!(read(D::Byte, "-128").member(D::UnsignedByte), Some(false));
    assert_eq!(read(D::Decimal, "-0.0"), read(D::UnsignedByte, "0"));
    assert_eq!(read(D::Decimal, ".1").member(D::Integer), Some(false));
    assert_eq!(read(D::String, "1").member(D::Integer), Some(false));
    assert_ne!(
        read(D::Integer, "9007199254740992"),
        read(D::Decimal, "9007199254740993.0")
    );
    let big = read(D::Integer, "18446744073709551616");
    assert_eq!(big.member(D::UnsignedLong), Some(false));
    assert_eq!(big, read(D::Decimal, "+018446744073709551616.00"));
    for (datatype, lexical) in [
        (D::Integer, "1.0"),
        (D::Decimal, "1e3"),
        (D::Byte, "-129"),
        (D::PositiveInteger, "-0"),
        (D::Int, "cat"),
        (D::Short, "+"),
        (D::UnsignedByte, "256"),
        (D::NonPositiveInteger, "1"),
    ] {
        assert_eq!(Value::read(datatype, lexical), Err(Unread::IllTyped));
    }
}

#[test]
fn time_retains_offsets_and_months() {
    let instant = read(D::DateTimeStamp, "2000-03-01T00:00:00Z");
    let local = read(D::DateTime, "2000-03-01T00:00:00");
    let offset = read(D::DateTime, "2000-03-01T01:00:00+01:00");
    assert_eq!(instant, read(D::DateTime, "2000-02-29T24:00:00.0-00:00"));
    assert_ne!(instant, offset);
    assert_ne!(instant, local);
    assert_eq!(local.member(D::DateTimeStamp), Some(false));
    assert_eq!(offset.member(D::DateTimeStamp), Some(true));
    for lexical in [
        "1900-02-29T00:00:00Z",
        "2000-02-29T00:00:00+14:01",
        "2000-02-29T24:00:00.0001",
        "2000-02-29T12:00:00.",
    ] {
        assert_eq!(Value::read(D::DateTime, lexical), Err(Unread::IllTyped));
    }
    let duration = |s| Value::duration(s).unwrap();
    assert_eq!(duration("P1Y2DT0.1S"), duration("P12MT48H0.100S"));
    assert_ne!(duration("P1M"), duration("P30D"));
    assert_eq!(duration("-PT0S"), duration("P0M"));
    assert_eq!(duration("PT.5S"), duration("PT0.50S"));
    assert_eq!(duration("PT1.S"), duration("PT1S"));
    assert_eq!(Value::duration("PT.S"), Err(Unread::IllTyped));
    assert_eq!(Value::duration("P1DT"), Err(Unread::IllTyped));
    assert_eq!(
        representatives(
            &[local, duration("P1M"), offset, duration("P30D"), instant],
            || Ok::<_, ()>(())
        )
        .unwrap(),
        [0, 1, 2, 3, 4]
    );
}

#[test]
fn strings_and_binary_values_respect_primitive_boundaries() {
    assert_eq!(read(D::Token, "a b"), read(D::String, "a b"));
    assert_eq!(read(D::PlainLiteral, "a@"), read(D::String, "a"));
    assert_eq!(read(D::Language, "en-GB").member(D::NcName), Some(true));
    assert_ne!(read(D::AnyUri, "a"), read(D::String, "a"));
    assert_eq!(read(D::HexBinary, "0a"), read(D::HexBinary, "0A"));
    assert_ne!(read(D::HexBinary, "0A"), read(D::Base64Binary, "Cg=="));
    assert_eq!(
        read(D::Base64Binary, "C g=="),
        read(D::Base64Binary, "Cg==")
    );
    assert_eq!(Value::read(D::Base64Binary, "Ch=="), Err(Unread::IllTyped));
    assert_eq!(Value::read(D::Name, "1x"), Err(Unread::IllTyped));
    assert_eq!(Value::read(D::XmlLiteral, "<x/>"), Err(Unread::Restricted));
    assert_eq!(read(D::String, "π").member(D::Name), None);
}

#[test]
fn lexical_forms_do_not_pass_through_xml_document_normalization() {
    for (datatype, lexical) in [
        (D::Integer, " 1 "),
        (D::NormalizedString, "a\tb"),
        (D::Token, " a\t  b "),
        (D::Base64Binary, "C  g=="),
        (D::Base64Binary, "Cg== "),
        (D::String, "\0"),
        (D::PlainLiteral, "\u{fffe}@"),
        (D::AnyUri, "\u{ffff}"),
    ] {
        assert_eq!(Value::read(datatype, lexical), Err(Unread::IllTyped));
    }
    assert_ne!(read(D::AnyUri, " a "), read(D::AnyUri, "a"));
    assert_eq!(
        read(D::String, "a\tb").member(D::NormalizedString),
        Some(false)
    );
}

#[test]
fn numbers_compare_exactly_as_decimals_and_by_promotion_beside_a_float() {
    use Ordering::{Equal, Greater, Less};
    let order = |left: (D, &str), right: (D, &str)| {
        let number = |(datatype, text)| Number::read(datatype, text).unwrap().unwrap();
        let (left, right) = (number(left), number(right));
        let order = left.compare(&right);
        assert_eq!(right.compare(&left), order.map(Ordering::reverse));
        order
    };
    let wide = "9007199254740993";
    let cases = [
        ((D::Integer, "-0"), (D::Decimal, "0.0"), Some(Equal)),
        ((D::Integer, "-10"), (D::Integer, "-9"), Some(Less)),
        ((D::Decimal, "0.09"), (D::Decimal, "0.1"), Some(Less)),
        ((D::Integer, "010"), (D::Integer, "9"), Some(Greater)),
        // The nearest double to the integer is one below it.
        (
            (D::Integer, wide),
            (D::Integer, "9007199254740992"),
            Some(Greater),
        ),
        (
            (D::Integer, wide),
            (D::Double, "9007199254740992"),
            Some(Equal),
        ),
        // A decimal takes the format of the number beside it.
        ((D::Decimal, "0.1"), (D::Float, "0.1"), Some(Equal)),
        ((D::Double, "0.1"), (D::Float, "0.1"), Some(Less)),
        ((D::Double, "-0"), (D::Float, "0"), Some(Equal)),
        ((D::Double, "NaN"), (D::Double, "NaN"), None),
        ((D::Float, "-INF"), (D::Integer, "-1"), Some(Less)),
    ];
    for (left, right, expected) in cases {
        assert_eq!(order(left, right), expected, "{left:?} {right:?}");
    }
}

#[test]
fn a_number_is_read_from_a_valid_form_of_a_numeric_datatype_alone() {
    assert!(Number::read(D::Boolean, "1").unwrap().is_none());
    assert!(Number::read(D::Byte, "128").is_err());
    let digits = |datatype, text| {
        let number = Number::read(datatype, text).unwrap().unwrap();
        number.digits()
    };
    assert_eq!(digits(D::Decimal, "-0012.3400"), Some((4, 2)));
    assert_eq!(digits(D::Double, "1.5"), None);
}
