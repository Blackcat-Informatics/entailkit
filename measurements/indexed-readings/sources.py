#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Write the theories of the study of indexed readings.

    sources.py exhaustive DIR
    sources.py development DIR
    sources.py tuning DIR
    sources.py evaluation DIR

`exhaustive` writes every tiny theory of a stated space, one file for each
set of rules. The space has two readings, two atoms without operands, each
claim state of each atom in each reading, seven sets of rules and four
sets of bridges. `development`, `tuning` and `evaluation` write the
sources of accounts, one file for each source, from three sets of seeds
that share no seed. Two sources of accounts have one seed only when they
differ in the bridge alone. The README states the space and the accounts.
The program runs no engine and computes no answer.
"""

import itertools
import pathlib
import random
import sys

HEAD = """reading r1 w0 alice t0 h0
reading r2 w0 bob t0 h0
family both r1 r2
"""
# The requests of every tiny theory.
REQUESTS = """ask r1 p
ask r1 q
ask r2 q
ask r2 q|!q
every both q
every both p|!p
every both p&!p
withdraw a
"""
# The sets of rules, by the name of their file.
RULES = {
    "none": (),
    "support": ("rule each +q :- +p",),
    "oppose": ("rule each -q :- +p",),
    "from_opposition": ("rule each +q :- -p",),
    "either": ("rule each +q :- +p", "rule each +q :- -p"),
    "glut": ("rule each +q :- +p", "rule each -q :- +p"),
    "local": ("rule r2 -p :- +q", "rule each +q :- +p"),
}
ALICE = "w0 alice t0 h0"
BOB = "w0 bob t0 h0"
# The sets of bridges.
BRIDGES = (
    (),
    (f"bridge b1 {ALICE} -> {BOB} + q signed-rules",),
    (f"bridge b1 {ALICE} -> {BOB} +- p signed-rules",),
    (
        f"bridge b1 {ALICE} -> {BOB} + q signed-rules",
        f"bridge b2 {BOB} -> {ALICE} - p signed-rules",
    ),
)
# The claim states of one atom in one reading: the signs claimed.
STATES = ("", "+", "-", "+-")
# The source of a claim, by its reading and its sign.
SOURCE = {("r1", "+"): "a", ("r1", "-"): "b", ("r2", "+"): "c", ("r2", "-"): "c"}


def theory(name, rules, bridges, states):
    """The text of one tiny theory."""
    slots = [(reading, atom) for reading in ("r1", "r2") for atom in ("p", "q")]
    claims = [
        f"claim {reading} {SOURCE[reading, sign]} {sign}{atom}"
        for (reading, atom), signs in zip(slots, states)
        for sign in signs
    ]
    lines = [f"== {name}", HEAD.rstrip(), *rules, *bridges, *claims, REQUESTS.rstrip()]
    return "\n".join(lines) + "\n"


def exhaustive(folder):
    """Write one file of theories for each set of rules."""
    folder.mkdir(parents=True, exist_ok=True)
    for rules_name, rules in RULES.items():
        parts = []
        for number, bridges in enumerate(BRIDGES):
            for states in itertools.product(range(len(STATES)), repeat=4):
                code = "".join(str(state) for state in states)
                name = f"{rules_name}_{number}_{code}"
                chosen = [STATES[state] for state in states]
                parts.append(theory(name, rules, bridges, chosen))
        (folder / f"tiny-{rules_name}.txt").write_text("".join(parts), encoding="utf-8")


# The rules of every account.
ACCOUNT_RULES = """rule each +is(X,D) :- +is(X,C), +sub(C,D)
rule each -is(X,D) :- +is(X,C), +apart(C,D)
rule each -is(X,C) :- -is(X,D), +sub(C,D)
"""
CLASSES = 48
THINGS = 24
APART = 6
# The numbers of readings, and the shares of an account that every reading
# keeps of the common account, in hundredths.
READINGS = (2, 4, 8)
SHARES = (0, 50, 100)
# The ranges of seeds of each split: the first seed of a range, and the seeds
# that the range gives to each number of readings at each share. An even count
# holds as many odd seeds as even ones, and an odd seed adds the denial. A
# split grows by a range of its own, so no seed of another range moves.
SEEDS = {
    "development": ((1001, 2),),
    "tuning": ((2001, 10),),
    "evaluation": ((3001, 14), (3127, 14)),
}


def drawn(common, own, share, rng):
    """One value of a reading: the common one with the stated chance."""
    return common if rng.randrange(100) < share else own


def below(above, lower, upper):
    """Whether a class is another or lies under it."""
    while lower != upper and lower:
        lower = above[lower]
    return lower == upper


def account(name, readings, share, bridge, seed):
    """The text of one source of accounts.

    Every reading gives each class but the first a class above it, each
    thing a class, and some pairs of classes that are apart. No class of
    a common pair lies under the other. A reading
    keeps each of these from the common account with the stated chance
    and draws it anew otherwise. Under an odd seed the last reading also
    denies that the first thing is in the first class, which it derives. The second
    reading states no class of the third thing, and the bridge carries
    that this thing is in the first class from the first reading.
    """
    rng = random.Random(f"accounts/{seed}")
    above = [rng.randrange(max(1, upper)) for upper in range(CLASSES)]
    home = [rng.randrange(CLASSES) for _ in range(THINGS)]
    apart = []
    while len(apart) < APART:
        pair = (rng.randrange(1, CLASSES), rng.randrange(1, CLASSES))
        if not below(above, *pair) and not below(above, *reversed(pair)):
            apart.append(pair)
    lines = [f"== {name}"]
    names = [f"r{number}" for number in range(readings)]
    for number, reading in enumerate(names):
        lines.append(f"reading {reading} w0 s{number} t0 h0")
    lines.append("family all " + " ".join(names))
    lines.append(ACCOUNT_RULES.rstrip())
    if bridge:
        lines.append("bridge carry w0 s0 t0 h0 -> w0 s1 t0 h0 + is(x2,c0) signed-rules")
    for number, reading in enumerate(names):
        own = random.Random(f"accounts/{seed}/{number}")
        for lower in range(1, CLASSES):
            upper = drawn(above[lower], own.randrange(lower), share, own)
            lines.append(f"claim {reading} s{number} +sub(c{lower},c{upper})")
        for thing in range(THINGS):
            held = drawn(home[thing], own.randrange(CLASSES), share, own)
            if thing == 2 and number == 1:
                continue
            source = "w" if thing == 0 and number == 0 else f"s{number}"
            lines.append(f"claim {reading} {source} +is(x{thing},c{held})")
        for left, right in apart:
            pair = drawn((left, right), (own.randrange(1, CLASSES), own.randrange(1, CLASSES)), share, own)
            lines.append(f"claim {reading} s{number} +apart(c{pair[0]},c{pair[1]})")
    if seed % 2:
        lines.append(f"claim {names[-1]} s{readings - 1} -is(x0,c0)")
    middle = above[home[1]]
    for reading in names:
        lines.append(f"ask {reading} is(x0,c0)")
    lines.append(f"ask r0 is(x1,c{middle})")
    lines.append("ask r1 is(x2,c0)")
    lines.append("every all is(x0,c0)")
    lines.append(f"every all is(x1,c{middle})|!is(x1,c{middle})")
    lines.append("withdraw w")
    return "\n".join(lines) + "\n"


def split_sources(split):
    """The sources of one split: each name with its readings, share, bridge
    and seed.

    Each seed serves one number of readings and one share, and gives one
    source without a bridge and its twin with one.
    """
    ranges = [(itertools.count(first), number) for first, number in SEEDS[split]]
    for share in SHARES:
        for readings in READINGS:
            taken = [itertools.islice(seeds, number) for seeds, number in ranges]
            for seed in itertools.chain.from_iterable(taken):
                for bridge in (0, 1):
                    name = f"accounts_{readings}_{share}_{bridge}_{seed}"
                    yield name, (readings, share, bridge, seed)


def accounts(folder, split):
    """Write the sources of accounts of one split."""
    folder.mkdir(parents=True, exist_ok=True)
    for name, shape in split_sources(split):
        (folder / f"{name}.txt").write_text(account(name, *shape), encoding="utf-8")


def main(arguments):
    """Run the command line."""
    if len(arguments) == 2 and arguments[0] == "exhaustive":
        exhaustive(pathlib.Path(arguments[1]))
        return 0
    if len(arguments) == 2 and arguments[0] in SEEDS:
        accounts(pathlib.Path(arguments[1]), arguments[0])
        return 0
    print(__doc__.strip(), file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
