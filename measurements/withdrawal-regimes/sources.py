# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Write the tuning sources of README.md and print the digest of each.

    python3 -B sources.py DIR
    python3 -B sources.py --smoke DIR

The first writes the layered and chain sources, copies the subtree
source after checking its digest and cuts the second subtree source from
it. The second writes three small sources that
are not tuning sources, to try the programs on.

The definition of a layered source, with the seed and the share:

- The generator is SplitMix. Its state starts at `seed * 16 + share_index`,
  where `share_index` is the position of the share in SHARES. A draw adds
  0x9E3779B97F4A7C15 to the state and mixes it: shift by 30 and multiply by
  0xBF58476D1CE4E5B9, shift by 27 and multiply by 0x94D049BB133111EB, and
  xor with the shift by 31. An index below n is the draw modulo n.
- The draws are, in this order: a Fisher-Yates shuffle of the whole first
  layer, from the last position down to the second, each position swapped
  with a drawn one at or below it, whose first atoms are those claimed in
  `withdrawn`; then the rule bodies layer by layer, atom by atom, rule by
  rule, body atom by body atom; then the question.
"""

import hashlib
from pathlib import Path
import sys

MASK = (1 << 64) - 1
# The name of each withdrawn share and the share itself, in sixteenths.
# The last three were added after the first five. They stand at the end so
# that the index of a share, which seeds its sources, does not move.
SHARES = (
    ("1of16", 1), ("1of4", 4), ("1of2", 8), ("3of4", 12), ("all", 16),
    ("5of16", 5), ("3of8", 6), ("7of16", 7),
)
SEEDS = (1, 2, 3, 4)
LAYERS = 64
WIDTH = 64
CHAIN = 4096
SUBTREE = "subtree-Q34379.txt"
SUBTREE_SHA256 = "31766523d42a4d96b83fa041c0bc9fd76203735cca97e3ed2951fd35c10fd596"
SUBTREE_SECOND = "subtree-Q34379-second.txt"


class SourceError(Exception):
    """A source that cannot be written."""


class Generator:
    """SplitMix."""

    def __init__(self, seed):
        self.state = seed & MASK

    def below(self, bound):
        """A drawn index below `bound`."""
        self.state = (self.state + 0x9E3779B97F4A7C15) & MASK
        mixed = self.state
        mixed = ((mixed ^ (mixed >> 30)) * 0xBF58476D1CE4E5B9) & MASK
        mixed = ((mixed ^ (mixed >> 27)) * 0x94D049BB133111EB) & MASK
        return (mixed ^ (mixed >> 31)) % bound


def layered(seed, share_index, layers, width):
    """The text of a layered source."""
    share = SHARES[share_index][1]
    generator = Generator(seed * 16 + share_index)
    order = list(range(width))
    for position in range(width - 1, 0, -1):
        other = generator.below(position + 1)
        order[position], order[other] = order[other], order[position]
    withdrawn = set(order[:(width * share + 8) // 16])
    lines = [
        f"claim {'withdrawn' if index in withdrawn else 'kept'} n0_{index}"
        for index in range(width)
    ]
    for layer in range(1, layers):
        for index in range(width):
            for _rule in range(2):
                drawn = [generator.below(width) for _atom in range(2)]
                body = " ".join(
                    f"n{layer - 1}_{atom}" for atom in dict.fromkeys(drawn))
                lines.append(f"rule n{layer}_{index} {body}")
    lines.append(f"ask n{layers - 1}_{generator.below(width)}")
    return "\n".join(lines) + "\n"


def chain(length):
    """The text of a chain whose one claim is withdrawn."""
    lines = ["claim withdrawn p0"]
    lines += [f"rule p{number + 1} p{number}" for number in range(length)]
    lines.append(f"ask p{length}")
    return "\n".join(lines) + "\n"


def subtree():
    """The text of the committed slice, whose digest must be the recorded
    one."""
    data = (Path(__file__).resolve().parent / SUBTREE).read_bytes()
    found = hashlib.sha256(data).hexdigest()
    if found != SUBTREE_SHA256:
        raise SourceError(
            f"{SUBTREE} has digest {found}, expected {SUBTREE_SHA256}")
    return data.decode()


def item_number(item):
    """The number of an item identifier."""
    if not item.startswith("Q") or not item[1:].isdigit():
        raise SourceError(f"{item} is no item identifier")
    return int(item[1:])


def second_subtree(text):
    """The slice with another class withdrawn.

    The rules and the claims are those of the committed slice. The scope
    `withdrawn` holds the instance statements of the class with the second
    most of them, which must be under a quarter of all. The question asks
    of the item with the least identifier among those statements.
    """
    rules, claims, root = [], [], None
    for line in text.splitlines():
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        if words[0] == "rule":
            rules.append(line)
        elif words[0] == "claim" and len(words) == 4:
            claims.append((words[2], words[3]))
        elif words[0] == "ask" and len(words) == 3 and root is None:
            root = words[1]
        else:
            raise SourceError(f"{SUBTREE} has the line {line!r}")
    if root is None:
        raise SourceError(f"{SUBTREE} has no question")
    counts = {}
    for relation, _ in claims:
        counts[relation] = counts.get(relation, 0) + 1
    # Ties fall to the class with the lesser identifier.
    ranked = sorted(counts, key=lambda name: (-counts[name], item_number(name)))
    if len(ranked) < 2:
        raise SourceError(f"{SUBTREE} claims of fewer than two classes")
    chosen = ranked[1]
    if counts[chosen] * 4 >= len(claims):
        raise SourceError(
            f"{chosen} holds {counts[chosen]} of {len(claims)} statements, "
            "which is no less than a quarter")
    asked = min((item for relation, item in claims if relation == chosen),
                key=item_number)
    lines = [
        "# SPDX-License-Identifier: CC0-1.0",
        f"# The slice of {SUBTREE} with another class withdrawn.",
        f"# withdrawn class: {chosen} with {counts[chosen]} statements",
        f"# asked item: {asked}",
        *rules,
    ]
    lines += [
        f"claim {'withdrawn' if relation == chosen else 'kept'} "
        f"{relation} {item}"
        for relation, item in claims
    ]
    lines.append(f"ask {root} {asked}")
    return "\n".join(lines) + "\n"


def tuning():
    """Each tuning source by name."""
    for share_index, (share, _) in enumerate(SHARES):
        for seed in SEEDS:
            yield (f"layered-{share}-{seed}.txt",
                   layered(seed, share_index, LAYERS, WIDTH))
    yield f"chain-{CHAIN}.txt", chain(CHAIN)
    committed = subtree()
    yield SUBTREE, committed
    yield SUBTREE_SECOND, second_subtree(committed)


def smoke():
    """Each smoke source by name."""
    yield "smoke-layered.txt", layered(999, 1, 8, 8)
    yield "smoke-chain.txt", chain(64)
    # The shape of a subtree source: a class with rules that are apart and
    # with statements of its own.
    yield "smoke-subtree.txt", (
        "rule Q1 Q2\nrule Q3 Q2\nrule Q1 Q3\n"
        "claim kept Q1 Q10\nclaim withdrawn Q2 Q11\nclaim kept Q3 Q12\n"
        "ask Q1 Q11\n")


def write(directory, sources):
    """Writes the sources and prints the digest of each."""
    # Every text is made before a file is written, so a fault writes none.
    made = list(sources)
    directory.mkdir(parents=True, exist_ok=True)
    for name, text in made:
        data = text.encode()
        (directory / name).write_bytes(data)
        print(f"{hashlib.sha256(data).hexdigest()}  {name}")


def main(arguments):
    """Runs the command line and returns its status."""
    chosen = tuning
    if arguments[:1] == ["--smoke"]:
        chosen, arguments = smoke, arguments[1:]
    if len(arguments) != 1:
        print("usage: sources.py [--smoke] DIR", file=sys.stderr)
        return 2
    try:
        write(Path(arguments[0]), chosen())
    except (SourceError, OSError) as error:
        print(f"sources: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
