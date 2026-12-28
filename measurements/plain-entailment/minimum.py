# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Simulate coverage of paired work and peak ratios on the tuning population."""

import json
import random
import sys

import cases

TRIALS = 1200
DRAWS = 400
SIZES = (32, 64, 96, 128, 160)


def measures(row):
    return row["instructions"] - row["load"], row["peak_bytes"]


def deviations(rows):
    """A resampled ratio exceeds the population ratio iff this sum is positive."""
    cells = {(r["seed"], r["layout"]): measures(r) for r in rows}
    population = sorted({r["seed"] for r in rows})
    columns = []
    for layout in cases.LAYOUTS[1:]:
        for index in (0, 1):
            base = [cells[s, "plain"][index] for s in population]
            trial = [cells[s, layout][index] for s in population]
            columns.append([t * sum(base) - b * sum(trial) for b, t in zip(base, trial, strict=True)])
    return list(zip(*columns, strict=True))


def coverage(population, size):
    rng = random.Random(2567 + size)
    covered = [0] * len(population[0])
    # Pack the signed deviations with an offset so one sum serves all six
    # ratios. The largest possible sum fits below the next field.
    offset = max(abs(x) for row in population for x in row) + 1
    bits = (2 * offset * size).bit_length()
    mask = (1 << bits) - 1
    packed = [sum((x + offset) << (i * bits) for i, x in enumerate(row)) for row in population]
    for _ in range(TRIALS):
        sample = rng.choices(packed, k=size)
        draws = [sum(rng.choices(sample, k=size)) for _ in range(DRAWS)]
        for i in range(len(covered)):
            values = sorted((x >> (i * bits)) & mask for x in draws)
            covered[i] += values[DRAWS // 40] <= offset * size <= values[-DRAWS // 40 - 1]
    return [x / TRIALS for x in covered]


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8") as results:
        records = list(map(json.loads, results))
    for size in SIZES:
        for shape in cases.STRATA:
            population = deviations([r for r in records if r["shape"] == shape])
            print(size, shape, *coverage(population, size), flush=True)
