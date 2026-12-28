// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A two-by-three product separates inverse images, updates and recovery.

use super::Fault;

type Pair = (bool, u8);

fn get(source: Pair) -> bool {
    source.0
}

fn put(view: bool, prior: Pair) -> Pair {
    (view, prior.1)
}

fn recover(view: bool, complement: Option<u8>) -> Option<Pair> {
    complement.filter(|&y| y < 3).map(|y| (view, y))
}

pub(super) fn check() -> Result<(), Fault> {
    let sources: Vec<_> = [false, true]
        .into_iter()
        .flat_map(|x| (0..3).map(move |y| (x, y)))
        .collect();
    for view in [false, true] {
        let preimages: Vec<_> = sources
            .iter()
            .copied()
            .filter(|&s| get(s) == view)
            .collect();
        if preimages != [(view, 0), (view, 1), (view, 2)]
            || recover(view, None).is_some()
            || recover(view, Some(3)).is_some()
        {
            return Err(Fault::Projection);
        }
        for &prior in &sources {
            let updated = put(view, prior);
            if put(get(prior), prior) != prior
                || get(updated) != view
                || !preimages.contains(&updated)
                || updated.1 != prior.1
                || put(!view, updated) != put(!view, prior)
                || recover(get(prior), Some(prior.1)) != Some(prior)
            {
                return Err(Fault::Projection);
            }
        }
    }
    Ok(())
}
