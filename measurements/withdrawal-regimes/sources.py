# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Write the tuning sources of README.md and print the digest of each.

    python3 -B sources.py DIR
    python3 -B sources.py --smoke DIR
    python3 -B sources.py --evaluation COUNT DIR

The first writes the layered and chain sources, copies the subtree
source after checking its digest and cuts the second subtree source from
it. The second writes three small sources that
are not tuning sources, to try the programs on. The third writes the
evaluation sources of a case record: COUNT layered sources of each
evaluation share, and the evaluation slice once it is fetched.

An evaluation source is admitted when its question depends on the
withdrawn scope: the answer that reads both scopes is supported, and one
derivation of it uses a claim of `withdrawn`. A layered evaluation source
takes the seeds from 101 upward in order, and a seed whose source is not
admitted is passed over and printed. The evaluation slice withdraws the
instance statements of the first class, in falling order of their number
and then in rising order of identifier, that holds under a quarter of
all and whose least item gives an admitted question.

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
# The shares of the evaluation sources, by their index in SHARES.
EVALUATION_SHARES = (0, 1, 6, 2, 4)
EVALUATION_SEED = 101
# The evaluation slice is the subtree below cheese, Q10943. It has no digest
# until the file is fetched, and no evaluation source is written of it then.
EVALUATION_SUBTREE = "subtree-Q10943.txt"
EVALUATION_SUBTREE_SHA256 = None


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


def subtree(name=SUBTREE, digest=SUBTREE_SHA256):
    """The text of a committed slice, whose digest must be the recorded
    one."""
    data = (Path(__file__).resolve().parent / name).read_bytes()
    found = hashlib.sha256(data).hexdigest()
    if found != digest:
        raise SourceError(f"{name} has digest {found}, expected {digest}")
    return data.decode()


def depends(rules, kept, withdrawn, goal):
    """Whether a ground question depends on the withdrawn scope.

    `rules` are pairs of a head and its body atoms. The question depends
    when `goal` is in the least model of the rules over both sets of
    claims, and one derivation of it uses a claim of `withdrawn`.
    """
    derived = set(kept) | set(withdrawn)
    using = set(withdrawn)
    changed = True
    while changed:
        changed = False
        for head, body in rules:
            if not all(atom in derived for atom in body):
                continue
            if head not in derived:
                derived.add(head)
                changed = True
            if head not in using and any(atom in using for atom in body):
                using.add(head)
                changed = True
    return goal in using


def lines_of(text):
    """The words of each line that is no comment."""
    for line in text.splitlines():
        words = line.split()
        if words and not words[0].startswith("#"):
            yield words


def layered_depends(text):
    """Whether the question of a layered source depends on the withdrawn
    scope."""
    rules, claims, goal = [], {"kept": [], "withdrawn": []}, None
    for words in lines_of(text):
        if words[0] == "rule":
            rules.append((words[1], words[2:]))
        elif words[0] == "claim":
            claims[words[1]].append(words[2])
        else:
            goal = words[1]
    return depends(rules, claims["kept"], claims["withdrawn"], goal)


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


def evaluation_subtree(text):
    """The evaluation slice with the class withdrawn that the rule names."""
    rules, claims, root = [], [], None
    for words in lines_of(text):
        if words[0] == "rule" and len(words) == 3:
            rules.append((words[1], words[2]))
        elif words[0] == "claim" and len(words) == 4:
            claims.append((words[2], words[3]))
        elif words[0] == "ask" and len(words) == 3 and root is None:
            root = words[1]
        else:
            raise SourceError(f"{EVALUATION_SUBTREE} has the line {words!r}")
    if root is None:
        raise SourceError(f"{EVALUATION_SUBTREE} has no question")
    counts = {}
    for relation, _ in claims:
        counts[relation] = counts.get(relation, 0) + 1
    ground = [(head, [body]) for head, body in rules]
    for chosen in sorted(
            counts, key=lambda name: (-counts[name], item_number(name))):
        if counts[chosen] * 4 >= len(claims):
            continue
        asked = min((item for relation, item in claims if relation == chosen),
                    key=item_number)
        # The rules have one variable, so the question is ground in the
        # classes that are claimed of the asked item.
        kept = [relation for relation, item in claims
                if item == asked and relation != chosen]
        if depends(ground, kept, [chosen], root):
            break
    else:
        raise SourceError(f"{EVALUATION_SUBTREE} has no admitted question")
    lines = [
        "# SPDX-License-Identifier: CC0-1.0",
        f"# The slice of {EVALUATION_SUBTREE} with the class withdrawn that",
        "# the rule of sources.py names.",
        f"# withdrawn class: {chosen} with {counts[chosen]} statements",
        f"# asked item: {asked}",
        *(f"rule {head} {body}" for head, body in rules),
    ]
    lines += [
        f"claim {'withdrawn' if relation == chosen else 'kept'} "
        f"{relation} {item}"
        for relation, item in claims
    ]
    lines.append(f"ask {root} {asked}")
    return "\n".join(lines) + "\n"


def evaluation(count):
    """Each evaluation source by name."""
    for share_index in EVALUATION_SHARES:
        share = SHARES[share_index][0]
        seed, admitted = EVALUATION_SEED, 0
        while admitted < count:
            text = layered(seed, share_index, LAYERS, WIDTH)
            if layered_depends(text):
                admitted += 1
                yield f"layered-{share}-{seed}.txt", text
            else:
                print(f"passed over: layered-{share}-{seed}")
            seed += 1
    if EVALUATION_SUBTREE_SHA256 is not None:
        yield ("evaluation-" + EVALUATION_SUBTREE, evaluation_subtree(
            subtree(EVALUATION_SUBTREE, EVALUATION_SUBTREE_SHA256)))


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
    elif arguments[:1] == ["--evaluation"] and arguments[1:2] and (
            arguments[1].isdigit()):
        count = int(arguments[1])
        chosen, arguments = (lambda: evaluation(count)), arguments[2:]
    if len(arguments) != 1:
        print("usage: sources.py [--smoke | --evaluation COUNT] DIR",
              file=sys.stderr)
        return 2
    try:
        write(Path(arguments[0]), chosen())
    except (SourceError, OSError) as error:
        print(f"sources: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
