// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! XML Schema strings, names and binary spellings.

use alloc::borrow::Cow;

use crate::{Datatype as D, Unread};

pub(super) const fn xml_char(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

fn normalized(text: &str) -> bool {
    !text.contains(['\t', '\n', '\r'])
}

fn token(text: &str) -> bool {
    normalized(text) && !text.starts_with(' ') && !text.ends_with(' ') && !text.contains("  ")
}

pub(super) fn read(datatype: D, text: &str) -> Result<&str, Unread> {
    if datatype != D::PlainLiteral {
        return Ok(text);
    }
    let (value, tag) = text.rsplit_once('@').ok_or(Unread::IllTyped)?;
    if tag.is_empty() {
        Ok(value)
    } else {
        Err(Unread::Restricted)
    }
}

fn language(text: &str) -> bool {
    text.split('-').enumerate().all(|(position, part)| {
        (1..=8).contains(&part.len())
            && part
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || (position > 0 && b.is_ascii_digit()))
    })
}

fn name(text: &str, datatype: D) -> Option<bool> {
    if !text.is_ascii() {
        return None;
    }
    let valid = text.bytes().enumerate().all(|(position, b)| {
        b.is_ascii_alphabetic()
            || b == b'_'
            || (datatype != D::NcName && b == b':')
            || ((datatype == D::NmToken || position > 0)
                && (b.is_ascii_digit() || matches!(b, b'.' | b'-')))
    });
    Some(!text.is_empty() && valid)
}

pub(super) fn member(text: &str, datatype: D) -> Option<bool> {
    Some(match datatype {
        D::PlainLiteral | D::String => true,
        D::NormalizedString => normalized(text),
        D::Token => token(text),
        D::Language => language(text),
        D::Name | D::NcName | D::NmToken => return name(text, datatype),
        _ => false,
    })
}

pub(super) fn hex(text: &str) -> Result<Cow<'_, str>, Unread> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Unread::IllTyped);
    }
    Ok(Cow::Owned(text.to_ascii_uppercase()))
}

pub(super) fn base64(text: &str) -> Result<Cow<'_, str>, Unread> {
    let mut value = Cow::Borrowed(text);
    if !token(text) {
        return Err(Unread::IllTyped);
    }
    if text.contains(' ') {
        value.to_mut().retain(|ch| ch != ' ');
    }
    let body = value.trim_end_matches('=');
    // The unused low bits of the final sextet must be zero. The remaining
    // spelling then identifies the bytes without decoding a second buffer.
    let padding = match value.len() - body.len() {
        0 => true,
        1 => body.ends_with(|ch| "AEIMQUYcgkosw048".contains(ch)),
        2 => body.ends_with(['A', 'Q', 'g', 'w']),
        _ => false,
    };
    let legal = body
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'));
    if padding && legal && value.len().is_multiple_of(4) {
        Ok(value)
    } else {
        Err(Unread::IllTyped)
    }
}
