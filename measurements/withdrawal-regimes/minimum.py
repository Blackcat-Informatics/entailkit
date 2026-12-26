# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Simulate the least number of sources at which the interval of the
registered protocol covers the true ratio of work.

    python3 -B minimum.py RESULTS.jsonl

The work of a run is its retired instructions less those of the run of
the same source and arm at a ceiling of 2 steps, which reads and prepares
the source and settles nothing. The work of a source in an arm is the
median over its kept pairs.

For each layered share, the population is its tuning sources, each with
the work of both arms. A trial draws a number of sources from it with
replacement and computes the paired 95% percentile interval of the total
work of the maintained arm over that of the rebuild, by resampling the
drawn sources with replacement. The interval covers when it contains the
ratio of the population. The generator and its seed are fixed, so one
results file gives one table.

The minimum is the least number of the list at which the coverage of
every share is at least 93%, at that number and at every greater one of
the list. A share whose engine pairs are not all measured is left out.
"""

import json
import random
import statistics
import sys

NUMBERS = (10, 20, 30, 40, 60)
TRIALS = 2000
RESAMPLES = 1000
LEVEL = 0.93
SEED = 20261225
LOAD_CEILING = 2
ARMS = ("rebuild", "maintain")


def populations(path):
    """The work of both arms on each measured layered source, by share."""
    with open(path, encoding="utf-8") as results:
        records = [json.loads(line) for line in results]
    load, pairs, lost = {}, {}, set()
    for record in records:
        if record.get("method", "engine") != "engine":
            continue
        source = record.get("source", "")
        if not source.startswith("layered-"):
            continue
        if record.get("not_measured"):
            lost.add(source)
        elif record["phase"] == "ceilings" and record["ceiling"] == LOAD_CEILING:
            load[source, record["arm"]] = record["instructions"]
        elif record["phase"] == "pairs" and not record["discarded"]:
            pairs.setdefault(source, {}).setdefault(record["arm"], []).append(
                record["instructions"])
    shares, dropped = {}, set()
    for source in sorted(pairs):
        share = source.split("-")[1]
        if source in lost:
            dropped.add(share)
            continue
        work = tuple(
            statistics.median(pairs[source][arm]) - load[source, arm]
            for arm in ARMS)
        shares.setdefault(share, []).append(work)
    return {share: works for share, works in shares.items()
            if share not in dropped}, sorted(dropped)


def ratio(works):
    """The total work of the maintained arm over that of the rebuild."""
    return sum(work[1] for work in works) / sum(work[0] for work in works)


def counts(generator, weights, number):
    """How often each of the weighted members is drawn in `number` draws
    with replacement."""
    left, weight, drawn = number, sum(weights), []
    for member in weights[:-1]:
        taken = (generator.binomialvariate(left, member / weight)
                 if left and member else 0)
        drawn.append(taken)
        left -= taken
        weight -= member
    return [*drawn, left]


def coverage(generator, population, number):
    """The share of trials whose interval contains the ratio of the
    population."""
    truth = ratio(population)

    def weighted(times):
        return (sum(count * work[1] for count, work in zip(times, population))
                / sum(count * work[0] for count, work in zip(times, population)))

    covered = 0
    for _ in range(TRIALS):
        drawn = counts(generator, [1] * len(population), number)
        ratios = sorted(
            weighted(counts(generator, drawn, number))
            for _ in range(RESAMPLES))
        low = ratios[int(0.025 * RESAMPLES)]
        high = ratios[int(0.975 * RESAMPLES) - 1]
        covered += low <= truth <= high
    return covered / TRIALS


def main(arguments):
    """Runs the command line and returns its status."""
    if len(arguments) != 1:
        print("usage: minimum.py RESULTS.jsonl", file=sys.stderr)
        return 2
    shares, dropped = populations(arguments[0])
    generator = random.Random(SEED)
    print("| Share | Sources | " + " | ".join(map(str, NUMBERS)) + " |")
    print("| --- | --- |" + " --- |" * len(NUMBERS))
    table = {}
    for share in sorted(shares):
        table[share] = [
            coverage(generator, shares[share], number) for number in NUMBERS]
        print(f"| {share} | {len(shares[share])} | "
              + " | ".join(f"{value:.3f}" for value in table[share]) + " |")
    least = [min(row[index] for row in table.values())
             for index in range(len(NUMBERS))]
    minimum = None
    for index in reversed(range(len(NUMBERS))):
        if least[index] < LEVEL:
            break
        minimum = NUMBERS[index]
    print(f"left out, not all measured: {', '.join(dropped) or 'none'}")
    print(f"minimum: {minimum if minimum is not None else 'above the list'}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
