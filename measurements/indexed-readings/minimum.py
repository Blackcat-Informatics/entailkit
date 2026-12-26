# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Simulate the least number of sources at which the intervals of the record
cover the true value of their statistic.

    python3 -B minimum.py [--trials N] [--seed N] [--numbers N,N] RESULTS.jsonl[.xz]

The population of a stratum is its tuning sources, each with the median work
of every arm under both policies at the greatest ceiling of the pilot. Nine
statistics are read of a stratum: the ratio of total work of each technique
under each policy, and the difference of the two ratios of each technique.

A trial draws a number of sources and computes the paired 95% percentile
interval of each statistic by resampling the drawn sources with replacement,
as the scoring tool does. The interval covers when it contains the value of
the population. The sources are drawn in two ways. `balanced` draws a third
of them from each number of readings, as the evaluation split is built, and
the interval still resamples them all together. `random` draws them from the
whole stratum.

The first table states the least and the greatest coverage over the nine
statistics of a stratum. The second states the coverage of each statistic at
the number of sources that a stratum of the record holds. The minimum is the
least number of the list at which every statistic of every stratum is covered
at 93% or more in both ways, at that number and at every greater one of the
list.

The minimum of the record is that of the command without an option. The
options repeat the simulation with other draws, and one results file and one
set of options give one table.
"""

import argparse
import json
import multiprocessing
import random
import sys

import study

# Multiples of the three numbers of readings.
NUMBERS = (12, 18, 24, 30, 36, 42, 60, 84, 126)
# The sources of a stratum of the record.
HELD = 84
TRIALS = 2000
RESAMPLES = 1000
LEVEL = 0.93
SEED = 20261225
# The processes that share the trials. The table does not depend on them.
WORKERS = 2
WAYS = ("balanced", "random")
# The cells of a source in the order of its packed work.
CELLS = tuple((arm, policy) for policy in study.PILOT for arm in study.ARMS)
# The names of the nine statistics, in the order of statistics_of.
STATISTICS = tuple(f"{name}, {kind}" for kind in (*study.PILOT, "effect") for name in study.TECHNIQUES)
# No sum of work over a resample reaches this many bits.
WIDTH = 48


def populations(path):
    """The packed work of each tuning source, by stratum and by its number
    of readings. A source with a cell that stopped is named and left out."""
    with study.opened(path) as results:
        records = [json.loads(line) for line in results]
    _, _, cost = study.costs(records)
    strata, dropped = {}, []
    for source in sorted({record["source"] for record in records}, key=study.shape):
        cells = [cost.get((source, *cell)) for cell in CELLS]
        if None in cells:
            dropped.append(source)
            continue
        packed = 0
        for place, cell in enumerate(cells):
            packed |= round(cell["work"]) << place * WIDTH
        readings, share, bridge, _ = study.shape(source)
        strata.setdefault((share, bridge), {}).setdefault(readings, []).append(packed)
    counts = {study.shape(record["source"])[0] for record in records}
    for stratum, groups in strata.items():
        if set(groups) != counts:
            raise SystemExit(f"the stratum {stratum} has no source left of some number of readings")
    return strata, dropped


def statistics_of(packed):
    """The nine statistics of a sum of packed work."""
    mask = (1 << WIDTH) - 1
    work = {cell: packed >> place * WIDTH & mask for place, cell in enumerate(CELLS)}
    plain, richer = (
        [work[candidate, policy] / work[base, policy] for base, candidate in study.TECHNIQUES.values()]
        for policy in study.PILOT
    )
    return (*plain, *richer, *(after - before for before, after in zip(plain, richer)))


def coverage(task):
    """The coverage of each statistic of one stratum at one number."""
    population, number, way, seed, trials = task
    generator = random.Random(seed)
    members = [work for group in population.values() for work in group]
    truth = statistics_of(sum(members))
    covered = [0] * len(truth)
    for _ in range(trials):
        if way == "balanced":
            drawn = [work for group in population.values()
                     for work in generator.choices(group, k=number // len(population))]
        else:
            drawn = generator.choices(members, k=number)
        resampled = [statistics_of(sum(generator.choices(drawn, k=number))) for _ in range(RESAMPLES)]
        for place, values in enumerate(zip(*resampled)):
            ordered = sorted(values)
            low, high = ordered[int(0.025 * RESAMPLES)], ordered[int(0.975 * RESAMPLES) - 1]
            covered[place] += low <= truth[place] <= high
    return [count / trials for count in covered]


def main(arguments):
    """Runs the command line and returns its status."""
    parser = argparse.ArgumentParser(prog="minimum.py", allow_abbrev=False)
    parser.add_argument("--trials", type=int, default=TRIALS)
    parser.add_argument("--seed", type=int, default=SEED)
    parser.add_argument("--numbers", type=lambda text: tuple(map(int, text.split(","))), default=NUMBERS)
    parser.add_argument("results")
    options = parser.parse_args(arguments)
    numbers = sorted(set(options.numbers))
    if options.trials < 1 or any(number < 3 or number % 3 for number in numbers):
        parser.error("one trial at least, and multiples of the three numbers of readings")
    strata, dropped = populations(options.results)
    keys = [(way, stratum, number) for way in WAYS for stratum in sorted(strata) for number in numbers]
    tasks = [(strata[stratum], number, way, f"{options.seed}/{way}/{stratum}/{number}", options.trials)
             for way, stratum, number in keys]
    with multiprocessing.Pool(WORKERS) as pool:
        table = dict(zip(keys, pool.map(coverage, tasks, chunksize=1)))
    print(study.table(["Draw", "Share", "Bridge", "Sources", *numbers], [
        [way, share, "with" if bridge else "without", sum(map(len, strata[share, bridge].values())),
         *(f"{min(held):.3f} to {max(held):.3f}" for held in (table[way, (share, bridge), number] for number in numbers))]
        for way in WAYS for share, bridge in sorted(strata)
    ]))
    if HELD in numbers:
        print(f"\nCoverage of each statistic at {HELD} sources, by share and bridge.\n")
        print(study.table(
            ["Draw", "Statistic", *(f"{share}, {'with' if bridge else 'without'}" for share, bridge in sorted(strata))],
            [[way, name, *(f"{table[way, stratum, HELD][place]:.3f}" for stratum in sorted(strata))]
             for way in WAYS for place, name in enumerate(STATISTICS)],
        ))
    print()
    minimum = None
    for number in reversed(numbers):
        if min(min(covered) for (_, _, held), covered in table.items() if held == number) < LEVEL:
            break
        minimum = number
    print(f"left out, not settled at the greatest ceiling: {', '.join(dropped) or 'none'}")
    print(f"minimum: {minimum if minimum is not None else 'above the list'}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
