// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A merge sort that also finds the first occurrence of each value.

use alloc::vec::Vec;
use core::borrow::Borrow;
use core::cmp::Ordering;

use crate::Value;

/// Returns the first index of each input's value, in input order.
/// Equal RDF values can therefore share one representative even when
/// their terms differ. For `n` inputs the allocation, result included,
/// is three arrays of `n` indices. The sort takes at most `n log₂ n`
/// value comparisons. Finding the representatives adds none.
/// The caller may interrupt the merge through `check` before each comparison.
///
/// # Errors
///
/// Returns the first error from `check` and discards the partial grouping.
pub fn representatives<'a, E>(
    values: &[impl Borrow<Value<'a>>],
    mut check: impl FnMut() -> Result<(), E>,
) -> Result<Vec<usize>, E> {
    group(values.len(), |i, j| {
        check()?;
        Ok(values[i].borrow().cmp(values[j].borrow()))
    })
}

fn group<E>(
    n: usize,
    mut compare: impl FnMut(usize, usize) -> Result<Ordering, E>,
) -> Result<Vec<usize>, E> {
    let mut first: Vec<_> = (0..n).collect();
    let mut order = first.clone();
    let mut scratch = alloc::vec![0; n];
    merge(&mut order, &mut scratch, &mut first, &mut compare)?;
    // Each link goes strictly left or points to itself. By the time a
    // link is followed its target already holds the first index.
    for index in 0..n {
        first[index] = first[first[index]];
    }
    Ok(first)
}

fn merge<E>(
    order: &mut [usize],
    scratch: &mut [usize],
    first: &mut [usize],
    compare: &mut impl FnMut(usize, usize) -> Result<Ordering, E>,
) -> Result<(), E> {
    if order.len() < 2 {
        return Ok(());
    }
    let middle = order.len() / 2;
    let (left, right) = order.split_at_mut(middle);
    merge(left, &mut scratch[..middle], first, compare)?;
    merge(right, &mut scratch[middle..], first, compare)?;
    let (mut i, mut j) = (0, 0);
    for slot in scratch.iter_mut() {
        let take_left = match (left.get(i), right.get(j)) {
            (Some(&a), Some(&b)) => match compare(a, b)? {
                Ordering::Less => true,
                Ordering::Greater => false,
                Ordering::Equal => {
                    // Consume the right value. Every equal value in the
                    // right run then meets this same left value.
                    first[b] = a;
                    false
                }
            },
            (Some(_), None) => true,
            _ => false,
        };
        *slot = if take_left {
            i += 1;
            left[i - 1]
        } else {
            j += 1;
            right[j - 1]
        };
    }
    order.copy_from_slice(scratch);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::group;

    #[test]
    fn merge_finds_every_first_occurrence_within_the_comparison_bound() {
        for n in 0_usize..=8 {
            for pattern in 0..3_usize.pow(n.try_into().unwrap()) {
                let value = |i: usize| pattern / 3_usize.pow(i.try_into().unwrap()) % 3;
                let mut comparisons = 0;
                let first = group(n, |i, j| {
                    comparisons += 1;
                    Ok::<_, ()>(value(i).cmp(&value(j)))
                })
                .unwrap();
                for (i, held) in first.into_iter().enumerate() {
                    assert_eq!(Some(held), (0..=i).find(|&j| value(j) == value(i)));
                }
                let max = [0, 0, 1, 3, 5, 8, 11, 14, 17];
                assert!(comparisons <= max[n]);
            }
        }
    }
}
