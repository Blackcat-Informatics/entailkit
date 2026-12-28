// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Time instants retain their offset. A duration keeps calendar months
//! apart from elapsed seconds.

use crate::Unread::{self, IllTyped, Restricted};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct DateTime<'a> {
    day: u32,
    second: u32,
    fraction: &'a str,
    offset: Option<i16>,
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit())
}

fn two(text: &str) -> Result<u32, Unread> {
    if text.len() == 2 && digits(text) {
        text.parse().map_err(|_syntax| IllTyped)
    } else {
        Err(IllTyped)
    }
}

fn fraction(text: &str) -> Result<(&str, &str), Unread> {
    match text.split_once('.') {
        None => Ok((text, "")),
        Some((whole, part)) if digits(part) => Ok((whole, part.trim_end_matches('0'))),
        _ => Err(IllTyped),
    }
}

fn day(text: &str) -> Result<u32, Unread> {
    let (ym, dd) = text.rsplit_once('-').ok_or(IllTyped)?;
    let (yyyy, mm) = ym.rsplit_once('-').ok_or(IllTyped)?;
    let year = yyyy.strip_prefix('-').unwrap_or(yyyy);
    if !digits(year) || year.len() < 4 || (year.len() > 4 && year.starts_with('0')) {
        return Err(IllTyped);
    }
    if yyyy.len() != 4 {
        return Err(Restricted);
    }
    let year = year.parse::<u32>().map_err(|_syntax| IllTyped)?;
    let month = two(mm)?.checked_sub(1).ok_or(IllTyped)? as usize;
    let day = two(dd)?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let lengths = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if day == 0 || day > *lengths.get(month).ok_or(IllTyped)? {
        return Err(IllTyped);
    }
    // Days before January 1, counting from the start of year zero.
    let before = 365 * year + year.div_ceil(4) - year.div_ceil(100) + year.div_ceil(400);
    Ok(before + lengths[..month].iter().sum::<u32>() + day)
}

fn zone(text: &str) -> Result<(&str, Option<i16>), Unread> {
    if let Some(time) = text.strip_suffix('Z') {
        return Ok((time, Some(0)));
    }
    let Some((time, offset)) = text.split_once(['+', '-']) else {
        return Ok((text, None));
    };
    let (hours, minutes) = offset.split_once(':').ok_or(IllTyped)?;
    let minutes = two(minutes)?;
    let amount = two(hours)? * 60 + minutes;
    if minutes >= 60 || amount > 14 * 60 {
        return Err(IllTyped);
    }
    let offset = i16::try_from(amount).map_err(|_syntax| IllTyped)?;
    Ok((
        time,
        Some(if text.contains('-') { -offset } else { offset }),
    ))
}

impl<'a> DateTime<'a> {
    pub(super) fn read(text: &'a str) -> Result<Self, Unread> {
        let (date, time) = text.split_once('T').ok_or(IllTyped)?;
        let (time, offset) = zone(time)?;
        let (hours, rest) = time.split_once(':').ok_or(IllTyped)?;
        let (minutes, seconds) = rest.split_once(':').ok_or(IllTyped)?;
        let (seconds, fraction) = fraction(seconds)?;
        let (h, m, s) = (two(hours)?, two(minutes)?, two(seconds)?);
        if m >= 60 || s >= 60 || h > 24 || (h == 24 && (m + s > 0 || !fraction.is_empty())) {
            return Err(IllTyped);
        }
        Ok(Self {
            day: day(date)? + u32::from(h == 24),
            second: h % 24 * 3600 + m * 60 + s,
            fraction,
            offset,
        })
    }

    pub(super) const fn zoned(self) -> bool {
        self.offset.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Duration<'a> {
    negative: bool,
    months: u64,
    seconds: u64,
    fraction: &'a str,
}

/// Reads components in grammar order. A missing unit contributes zero.
fn component(input: &mut &str, unit: char) -> Result<u64, Unread> {
    if let Some((text, rest)) = input.split_once(unit) {
        *input = rest;
        magnitude(text)
    } else {
        Ok(0)
    }
}

fn magnitude(text: &str) -> Result<u64, Unread> {
    if !digits(text) {
        return Err(IllTyped);
    }
    text.parse().map_err(|_overflow| Restricted)
}

fn combine(high: u64, scale: u64, low: u64) -> Result<u64, Unread> {
    high.checked_mul(scale)
        .and_then(|part| part.checked_add(low))
        .ok_or(Restricted)
}

impl<'a> Duration<'a> {
    pub(super) fn read(text: &'a str) -> Result<Self, Unread> {
        let body = text
            .strip_prefix('-')
            .unwrap_or(text)
            .strip_prefix('P')
            .ok_or(IllTyped)?;
        let (mut date, mut time) = match body.split_once('T') {
            Some((_, "")) => return Err(IllTyped),
            None if body.is_empty() => return Err(IllTyped),
            Some(parts) => parts,
            None => (body, ""),
        };
        let years = component(&mut date, 'Y')?;
        let months = combine(years, 12, component(&mut date, 'M')?)?;
        let days = component(&mut date, 'D')?;
        if !date.is_empty() {
            return Err(IllTyped);
        }
        let hours = combine(days, 24, component(&mut time, 'H')?)?;
        let minutes = combine(hours, 60, component(&mut time, 'M')?)?;
        let (whole, fraction) = if time.is_empty() {
            (0, "")
        } else {
            // XSD duSecondFrag admits a decimal with digits on either
            // side of the point. A dateTime still requires both sides.
            let numeral = time.strip_suffix('S').ok_or(IllTyped)?;
            match numeral.split_once('.') {
                Some(("", part)) if digits(part) => (0, part.trim_end_matches('0')),
                Some((whole, "")) => (magnitude(whole)?, ""),
                _ => {
                    let (whole, part) = fraction(numeral)?;
                    (magnitude(whole)?, part)
                }
            }
        };
        let seconds = combine(minutes, 60, whole)?;
        let zero = months == 0 && seconds == 0 && fraction.is_empty();
        Ok(Self {
            negative: text.starts_with('-') && !zero,
            months,
            seconds,
            fraction,
        })
    }
}
