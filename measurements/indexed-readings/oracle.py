# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Judge indexed reading theories by the definitions of README.md beside this file.

The mode `exhaustive` enumerates every valuation and applies each definition to
them. The mode `least` computes the least closed valuation by iteration and
answers only where that valuation settles the judgment. Each output line is one
JSON object.

    python3 -B oracle.py exhaustive FILE POLICY [POLICY ...]
    python3 -B oracle.py least FILE POLICY [POLICY ...]

The exit status is 2 when the command is wrong, a theory is too large to
enumerate or the least valuation does not settle a judgment. Nothing is then
written to standard output.
"""

import itertools
import json
from pathlib import Path
import re
import sys

# Each policy: admissible valuations, algebra, designation.
POLICIES = {
    "least": ("least", "strong", "tb"),
    "least-t": ("least", "strong", "t"),
    "fde": ("fde", "strong", "tb"),
    "fde-t": ("fde", "strong", "t"),
    "k3": ("k3", "strong", "tb"),
    "k3-weak": ("k3", "weak", "tb"),
    "lp": ("lp", "strong", "tb"),
    "classical": ("classical", "strong", "tb"),
}
# The refusal reasons; the first one present decides.
REASONS = (
    "unbound-index",
    "unknown-reading",
    "duplicate-index",
    "duplicate-name",
    "unknown-family",
    "unknown-consequence",
    "unstratified",
    "malformed",
)
MOST_MARK_BITS = 16
SUPPORT, OPPOSITION = 0, 1
UNIVERSAL = (
    "universal_support",
    "universal_opposition",
    "uncontested_support",
    "uncontested_opposition",
)

NAME = r"[A-Za-z0-9_]+"
ATOM = rf"{NAME}(?:\({NAME}(?:,{NAME})*\))?"
TOKEN = re.compile(rf" +|[!&|()]|{ATOM}")


class OracleError(Exception):
    """A failure that ends the run."""


class Malformed(Exception):
    """A line that does not follow the grammar."""


class Unsettled(Exception):
    """A judgment that the least valuation does not decide."""


# Reading the text.

def require(condition):
    """Raise Malformed unless the condition holds."""
    if not condition:
        raise Malformed()


def name(word):
    """The word, when it is a name."""
    require(re.fullmatch(NAME, word) is not None)
    return word


def atom(text):
    """An atom as a pair of relation and operands."""
    require(re.fullmatch(ATOM, text) is not None)
    relation, _, rest = text.partition("(")
    return relation, tuple(rest[:-1].split(",")) if rest else ()


def is_variable(operand):
    """Whether an operand is a variable."""
    return "A" <= operand[0] <= "Z"


def ground_atom(text):
    """An atom with no variable."""
    result = atom(text)
    require(not any(map(is_variable, result[1])))
    return result


def literal(text, signs):
    """A literal as a pair of sign and atom."""
    require(len(text) > 1 and text[0] in signs)
    return text[0], atom(text[1:])


def formula(text):
    """The tree of a formula."""
    tokens, at = [], 0
    while at < len(text):
        match = TOKEN.match(text, at)
        require(match is not None)
        if match.group().strip(" "):
            tokens.append(match.group())
        at = match.end()
    tokens.reverse()

    def disjunction():
        """Parse the loosest level."""
        tree = conjunction()
        while tokens and tokens[-1] == "|":
            tokens.pop()
            tree = ("|", tree, conjunction())
        return tree

    def conjunction():
        """Parse the middle level."""
        tree = unary()
        while tokens and tokens[-1] == "&":
            tokens.pop()
            tree = ("&", tree, unary())
        return tree

    def unary():
        """Parse a negation, a bracketed formula or an atom."""
        require(bool(tokens))
        token = tokens.pop()
        if token == "!":
            return ("!", unary())
        if token == "(":
            tree = disjunction()
            require(bool(tokens) and tokens.pop() == ")")
            return tree
        return ("atom", ground_atom(token))

    tree = disjunction()
    require(not tokens)
    return tree


def formula_atoms(tree):
    """The atoms of a formula tree."""
    if tree[0] == "atom":
        yield tree[1]
    else:
        for part in tree[1:]:
            yield from formula_atoms(part)


def content_lines(text):
    """The lines that are neither comments nor empty."""
    return [line for line in text.splitlines() if line.strip(" ") and not line.startswith("#")]


def split_theories(text, stem):
    """The name, header validity and lines of each theory in a file."""
    lines = content_lines(text)
    if not lines or lines[0].split()[0] != "==":
        return [(stem, True, lines)]
    theories = []
    for line in lines:
        words = [word for word in line.split(" ") if word]
        if words[0] == "==":
            valid = len(words) == 2 and re.fullmatch(NAME, words[1]) is not None
            theories.append((" ".join(words[1:]), valid, []))
        else:
            theories[-1][2].append(line)
    return theories


def parse_line(line, theory):
    """Add the statement of one line to the theory."""
    words = [word for word in line.split(" ") if word]
    keyword, rest = words[0], words[1:]
    if keyword == "reading":
        require(len(rest) == 5)
        index = tuple(word if word == "?" else name(word) for word in rest[1:])
        theory["readings"].append((name(rest[0]), index))
    elif keyword == "rule":
        require(len(rest) >= 4 and rest[2] == ":-")
        scope = name(rest[0])
        head = literal(rest[1], "+-")
        body = [literal(part, "+-~") for part in " ".join(rest[3:]).split(", ")]
        theory["rules"].append((scope, head, body))
    elif keyword == "claim":
        require(len(rest) == 3)
        sign, stated = literal(rest[2], "+-")
        require(not any(map(is_variable, stated[1])))
        theory["claims"].append((name(rest[0]), name(rest[1]), sign, stated))
    elif keyword == "bridge":
        require(len(rest) == 13 and rest[5] == "->")
        ends = [tuple(word if word == "?" else name(word) for word in part)
                for part in (rest[1:5], rest[6:10])]
        require(rest[10] in ("+", "-", "+-"))
        # The relation word is any word; a name other than the defined one is its own fault.
        theory["bridges"].append(
            (name(rest[0]), ends[0], ends[1], rest[10], ground_atom(rest[11]), rest[12]))
    elif keyword == "family":
        require(len(rest) >= 1)
        theory["families"].append((name(rest[0]), [name(word) for word in rest[1:]]))
    elif keyword in ("ask", "every"):
        require(len(rest) >= 2)
        text = line.lstrip(" ").split(" ", 1)[1].lstrip(" ").split(" ", 1)[1]
        theory[keyword].append((name(rest[0]), text.replace(" ", ""), formula(text)))
    elif keyword == "withdraw":
        require(len(rest) == 1)
        theory["withdraw"].append(name(rest[0]))
    else:
        raise Malformed()


def theory_atoms(theory, claims):
    """Every atom that the theory writes, with the given claims."""
    for _, head, body in theory["rules"]:
        yield head[1]
        for _, stated in body:
            yield stated
    for claim in claims:
        yield claim[3]
    for bridge in theory["bridges"]:
        yield bridge[4]
    for request in theory["ask"] + theory["every"]:
        yield from formula_atoms(request[2])


def layers_of(theory):
    """The layer of each relation, or None when the theory is unstratified."""
    edges = set()
    for _, head, body in theory["rules"]:
        for sign, stated in body:
            edges.add((head[1][0], stated[0], 1 if sign == "~" else 0))
    layers = {relation: 0 for edge in edges for relation in edge[:2]}
    changed = True
    while changed:
        changed = False
        for head, read, step in edges:
            if layers[head] < layers[read] + step:
                layers[head] = layers[read] + step
                if layers[head] > len(layers):
                    return None
                changed = True
    return layers


def admit(theory):
    """The refusal reason of a theory, or None."""
    faults = set()
    readings = theory["readings"]
    declared = {reading for reading, _ in readings}
    indexes = [index for _, index in readings]
    for scope, _, _ in theory["rules"]:
        if scope != "each" and scope not in declared:
            faults.add("unknown-reading")
    named = [claim[0] for claim in theory["claims"]] + [ask[0] for ask in theory["ask"]]
    named += [member for _, members in theory["families"] for member in members]
    if any(reading not in declared for reading in named):
        faults.add("unknown-reading")
    for _, origin, target, _, _, consequence in theory["bridges"]:
        for end in (origin, target):
            if "?" in end:
                faults.add("unbound-index")
            elif end not in indexes:
                faults.add("unknown-reading")
        if consequence != "signed-rules":
            faults.add("unknown-consequence")
    bound = [index for index in indexes if "?" not in index]
    if len(set(bound)) != len(bound):
        faults.add("duplicate-index")
    for kind in ("readings", "bridges", "families"):
        names = [entry[0] for entry in theory[kind]]
        if len(set(names)) != len(names):
            faults.add("duplicate-name")
    families = {family for family, _ in theory["families"]}
    if any(request[0] not in families for request in theory["every"]):
        faults.add("unknown-family")
    if layers_of(theory) is None:
        faults.add("unstratified")
    arities = {}
    for relation, operands in theory_atoms(theory, theory["claims"]):
        if arities.setdefault(relation, len(operands)) != len(operands):
            faults.add("malformed")
    for _, head, body in theory["rules"]:
        bound_variables = {o for sign, stated in body if sign != "~" for o in stated[1]}
        used = {o for _, stated in [head, *body] for o in stated[1] if is_variable(o)}
        if not used <= bound_variables:
            faults.add("malformed")
    if len(theory["withdraw"]) > 1:
        faults.add("malformed")
    if theory["malformed"]:
        faults.add("malformed")
    return next((reason for reason in REASONS if reason in faults), None)


def read_theory(title, header_valid, lines):
    """The statements of one theory."""
    theory = {key: [] for key in (
        "readings", "rules", "claims", "bridges", "families", "ask", "every", "withdraw")}
    theory["name"] = title
    theory["malformed"] = not header_valid
    for line in lines:
        try:
            parse_line(line, theory)
        except Malformed:
            theory["malformed"] = True
    return theory


# Grounding. A mark is the number 2 * (reading * atoms + atom) + sign.

def ground(theory, claims):
    """The atoms and the ground closure constraints of a theory with the given claims.

    A constraint is (layer, premises, negated, conclusion): when every premise
    mark is present and every negated mark is absent, the conclusion mark is
    present.
    """
    # The atoms are those of the whole theory, so a withdrawal removes none.
    written = list(theory_atoms(theory, theory["claims"]))
    constants = sorted({o for _, operands in written for o in operands if not is_variable(o)})
    arities = {relation: len(operands) for relation, operands in written}
    atoms = [(relation, operands)
             for relation in sorted(arities)
             for operands in itertools.product(constants, repeat=arities[relation])]
    number = {stated: at for at, stated in enumerate(atoms)}
    readings = [reading for reading, _ in theory["readings"]]
    reading_at = {reading: at for at, reading in enumerate(readings)}
    index_at = {index: at for at, (_, index) in enumerate(theory["readings"]) if "?" not in index}
    layers = layers_of(theory)

    def mark(reading, stated, sign):
        """The number of one mark."""
        return 2 * (reading * len(atoms) + number[stated]) + (OPPOSITION if sign == "-" else SUPPORT)

    constraints = [(0, (), (), mark(reading_at[reading], stated, sign))
                   for reading, _, sign, stated in claims]
    for scope, head, body in theory["rules"]:
        variables = sorted({o for _, stated in [head, *body] for o in stated[1] if is_variable(o)})
        holds_in = range(len(readings)) if scope == "each" else [reading_at[scope]]
        layer = layers[head[1][0]]
        for values in itertools.product(constants, repeat=len(variables)):
            binding = dict(zip(variables, values))

            def replaced(stated):
                """The ground atom of one atom under the binding."""
                return stated[0], tuple(binding.get(o, o) for o in stated[1])

            for reading in holds_in:
                constraints.append((
                    layer,
                    tuple(mark(reading, replaced(s), sign) for sign, s in body if sign != "~"),
                    tuple(mark(reading, replaced(s), "+") for sign, s in body if sign == "~"),
                    mark(reading, replaced(head[1]), head[0]),
                ))
    for _, origin, target, signs, stated, _ in theory["bridges"]:
        for sign in signs:
            constraints.append((
                layers.get(stated[0], 0),
                (mark(index_at[origin], stated, sign),),
                (),
                mark(index_at[target], stated, sign),
            ))
    return atoms, constraints


# The least closed valuation, by each of the two methods.

def mask(marks):
    """The bit mask of a collection of marks."""
    result = 0
    for one in marks:
        result |= 1 << one
    return result


def closed_valuations(bits, implications):
    """Every valuation, as a bit mask, that satisfies every implication."""
    return [v for v in range(1 << bits)
            if all(v & premise != premise or v & conclusion for premise, conclusion in implications)]


def enumerate_model(bits, constraints):
    """The least closed valuation and, without default negation, every closed one.

    With default negation each layer keeps the constraints up to that layer
    whose negated marks are absent from the model of the layers below, and takes
    the least member of the valuations closed under them.
    """
    negation = any(negated for _, _, negated, _ in constraints)
    top_layer = max((c[0] for c in constraints), default=0)
    model = 0
    for layer in range(top_layer + 1) if negation else [top_layer]:
        implications = [(mask(premises), 1 << conclusion)
                        for at, premises, negated, conclusion in constraints
                        if at <= layer and not model & mask(negated)]
        closed = closed_valuations(bits, implications)
        if not closed:
            raise OracleError("no closed valuation")
        model = closed[0]
        for valuation in closed:
            model &= valuation
        if model not in closed:
            raise OracleError("the closed valuations have no least member")
    return model, None if negation else closed


def iterate_model(constraints):
    """The least closed valuation as a set of marks, built layer by layer."""
    marks = set()
    for layer in sorted({c[0] for c in constraints}):
        changed = True
        while changed:
            changed = False
            for at, premises, negated, conclusion in constraints:
                if (at <= layer and conclusion not in marks
                        and all(p in marks for p in premises)
                        and not any(n in marks for n in negated)):
                    marks.add(conclusion)
                    changed = True
    return marks


# Judging.

def value(tree, atom_value, weak):
    """The value of a formula as a pair of support and opposition."""
    if tree[0] == "atom":
        return atom_value(tree[1])
    if tree[0] == "!":
        support, opposition = value(tree[1], atom_value, weak)
        return opposition, support
    left = value(tree[1], atom_value, weak)
    right = value(tree[2], atom_value, weak)
    if weak and (not any(left) or not any(right)):
        return False, False
    if tree[0] == "&":
        return left[0] and right[0], left[1] or right[1]
    return left[0] or right[0], left[1] and right[1]


def designated(result, designation):
    """Whether a value is designated."""
    return result[0] and (designation == "tb" or not result[1])


def admissible(kind, gap, glut):
    """Whether a closed valuation with this gap and glut is admissible."""
    return {"fde": True, "k3": not glut, "lp": not gap, "classical": not gap and not glut}[kind]


def judge_exhaustive(problem, reading, tree, policy):
    """Support and opposition over every admissible valuation, or None when there is none."""
    kind, algebra, designation = POLICIES[policy]
    atoms, least, closed = problem["atoms"], problem["least"], problem["closed"]
    base = 2 * reading * len(atoms)
    supports = mask(base + 2 * at for at in range(len(atoms)))
    if kind == "least":
        valuations = [least]
    else:
        valuations = [v for v in closed
                      if admissible(kind,
                                    (v | v >> 1) & supports != supports,
                                    bool(v & (v >> 1) & supports))]
    if not valuations:
        return None
    number = problem["number"]
    support = opposition = True
    for valuation in valuations:
        def atom_value(stated, valuation=valuation):
            """The two marks of one atom in the reading."""
            at = base + 2 * number[stated]
            return bool(valuation >> at & 1), bool(valuation >> (at + 1) & 1)

        result = value(tree, atom_value, algebra == "weak")
        support = support and designated(result, designation)
        opposition = opposition and designated((result[1], result[0]), designation)
    return support, opposition


def judge_least(problem, reading, tree, policy):
    """Support and opposition from the least closed valuation alone, or None.

    These arguments concern theories without default negation, where L is the
    least closed valuation and every closed valuation contains L. Under the
    strong algebra the support and the opposition of a formula only grow when
    marks are added: negation exchanges them and the other connectives are
    monotone in them.

    least, least-t: L is the one admissible valuation.
    fde: L is admissible and has the fewest marks, so a value designated by tb
      in L is designated in every closed valuation.
    fde-t: the valuation with every mark is closed, and it makes every formula a
      glut, which t does not designate. Nothing is supported or opposed.
    k3, k3-weak: a glut of L in the reading is in every closed valuation, so no
      valuation is admissible. Otherwise L is admissible. The weak algebra is
      monotone on the values without glut, so L again decides.
    classical: a glut of L in the reading leaves no admissible valuation. When L
      has neither gap nor glut there, L is admissible and decides. With a gap and
      no glut, whether an admissible valuation exists is not settled here.
    lp: the valuation with every mark is admissible, so there is a valuation.
      When L has no gap in the reading, L is admissible and decides. Otherwise a
      value designated in L is designated everywhere, but a value that L does not
      designate is not settled here.
    """
    kind, algebra, designation = POLICIES[policy]
    number, marks = problem["number"], problem["least"]
    base = 2 * reading * len(number)

    def atom_value(stated):
        """The two marks of one atom in the reading."""
        at = base + 2 * number[stated]
        return at in marks, at + 1 in marks

    values = [atom_value(stated) for stated in number]
    gap = any(not any(pair) for pair in values)
    glut = any(all(pair) for pair in values)
    if policy == "fde-t":
        return False, False
    if kind in ("k3", "classical") and glut:
        return None
    if kind == "classical" and gap:
        raise Unsettled()
    result = value(tree, atom_value, algebra == "weak")
    answer = (designated(result, designation),
              designated((result[1], result[0]), designation))
    if kind == "lp" and gap and not all(answer):
        raise Unsettled()
    return answer


def build_problem(mode, theory, claims):
    """The atoms and models that the judgments of one claim set read."""
    atoms, constraints = ground(theory, claims)
    problem = {
        "atoms": atoms,
        "number": {stated: at for at, stated in enumerate(atoms)},
        "negation": any(sign == "~" for _, _, body in theory["rules"] for sign, _ in body),
    }
    if mode == "exhaustive":
        bits = 2 * len(theory["readings"]) * len(atoms)
        if bits > MOST_MARK_BITS:
            raise OracleError(f"theory {theory['name']}: {bits} mark bits exceed {MOST_MARK_BITS}")
        problem["least"], problem["closed"] = enumerate_model(bits, constraints)
    else:
        problem["least"] = iterate_model(constraints)
    return problem


def yes_no(flag):
    """The text of a judgment value."""
    return "yes" if flag else "no"


def reading_status(answer):
    """The status of a support and opposition pair."""
    return {(True, False): "supported", (False, True): "opposed",
            (True, True): "both", (False, False): "neither"}[answer]


def judgments(mode, theory, claims, policies, suffix):
    """The output records of every request for one claim set."""
    problem = build_problem(mode, theory, claims)
    judge = judge_exhaustive if mode == "exhaustive" else judge_least
    reading_at = {reading: at for at, (reading, _) in enumerate(theory["readings"])}
    families = dict(theory["families"])

    def evaluated(policy):
        """Whether the policy is defined for this theory."""
        return policy == "least" or not problem["negation"]

    def unsettled(reading, policy):
        """The error for a judgment that this mode cannot give."""
        return OracleError(f"theory {theory['name']}, reading {reading}, policy {policy}: "
                           "the least valuation does not settle the judgment")

    for at, (reading, text, tree) in enumerate(theory["ask"], 1):
        for policy in policies:
            status, answer = "not-evaluated", None
            if evaluated(policy):
                try:
                    answer = judge(problem, reading_at[reading], tree, policy)
                except Unsettled:
                    raise unsettled(reading, policy) from None
                status = "no-valuation" if answer is None else reading_status(answer)
            yield {
                "theory": theory["name"], "id": f"ask.{at}{suffix}", "kind": "reading",
                "reading": reading, "index": list(theory["readings"][reading_at[reading]][1]),
                "formula": text, "policy": policy, "status": status,
                "support": None if answer is None else yes_no(answer[0]),
                "opposition": None if answer is None else yes_no(answer[1]),
            }
    for at, (family, text, tree) in enumerate(theory["every"], 1):
        members = families[family]
        for policy in policies:
            answers, open_member = [], None
            if not evaluated(policy):
                status = "not-evaluated"
            else:
                for member in members:
                    try:
                        answers.append(judge(problem, reading_at[member], tree, policy))
                    except Unsettled:
                        open_member = member
                # A member without a valuation decides the family whatever is open.
                if not members:
                    status = "empty-family"
                elif None in answers:
                    status = "no-valuation"
                elif open_member is not None:
                    raise unsettled(open_member, policy)
                else:
                    status = "judged"
            values = [None] * len(UNIVERSAL)
            if status == "judged":
                support = all(s for s, _ in answers)
                opposition = all(o for _, o in answers)
                values = [yes_no(flag) for flag in (
                    support,
                    opposition,
                    support and not any(o for _, o in answers),
                    opposition and not any(s for s, _ in answers),
                )]
            yield {
                "theory": theory["name"], "id": f"every.{at}{suffix}", "kind": "family",
                "family": family, "members": members, "formula": text, "policy": policy,
                "status": status, **dict(zip(UNIVERSAL, values)),
            }


def records(mode, theory, policies):
    """The output records of one theory."""
    reason = admit(theory)
    if reason is not None:
        yield {"theory": theory["name"], "refused": reason}
        return
    yield from judgments(mode, theory, theory["claims"], policies, "")
    for source in theory["withdraw"]:
        kept = [claim for claim in theory["claims"] if claim[1] != source]
        yield from judgments(mode, theory, kept, policies, ".after")


def main(arguments):
    """Judge every theory of the file and print the records."""
    if (len(arguments) < 3 or arguments[0] not in ("exhaustive", "least")
            or any(policy not in POLICIES for policy in arguments[2:])):
        print("usage: oracle.py exhaustive|least FILE POLICY [POLICY ...]\n"
              f"policies: {' '.join(POLICIES)}", file=sys.stderr)
        return 2
    mode, path, policies = arguments[0], Path(arguments[1]), arguments[2:]
    try:
        output = [
            json.dumps(record, separators=(",", ":"), ensure_ascii=False)
            for entry in split_theories(path.read_text(encoding="utf-8"), path.stem)
            for record in records(mode, read_theory(*entry), policies)
        ]
    except (OracleError, OSError, UnicodeError) as error:
        print(f"oracle: {error}", file=sys.stderr)
        return 2
    sys.stdout.write("".join(line + "\n" for line in output))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
