# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Audit retained proof frames, complete ledgers and stopped prefixes."""

import struct

from oracle import HEADER, mask, require

LEDGER = struct.Struct("<7I4B")


def nodes(members):
    # A nonempty prefix forks into two calls. Count distinct prefixes at
    # each length to obtain the construction charge without building a DAG.
    return 1 + 2 * sum(len({i >> bit for i in members}) for bit in range(1, 7))


def diagram(data):
    roots = struct.unpack_from("<3B", data)
    columns = [0, (1 << 64) - 1]
    levels = [-1, -1]
    seen = set()
    for bit, low, high in struct.iter_unpack("<3B", data[3:]):
        require(
            low != high and max(levels[low], levels[high]) < bit < 6,
            "invalid dependency",
        )
        require((bit, low, high) not in seen, "duplicate node")
        seen.add((bit, low, high))
        keep = mask(i for i in range(64) if i & (1 << bit))
        columns.append((columns[high] & keep) | (columns[low] & ~keep))
        levels.append(bit)
    return tuple(columns[i] for i in roots)


def coverage(q, topic, layout, shared, proof, answer):
    counter = q.truth()[topic]
    require(answer == bytes([counter]), "counterexample")
    visited = 64 if counter == 255 else counter + 1
    if topic and shared:
        require(not proof, "repeated evidence")
        return 0, visited
    rows = q.rows
    a = {i for i, (first, _) in rows.items() if first == 0}
    b = {i for i, (_, second) in rows.items() if second == 0}
    search = q.size
    if layout == 0:
        expected = bytes(n for i in rows for n in [i, 1 + 2 * (i in a) + 4 * (i in b)])
        require(proof == expected, "dropped or changed reading")
    else:
        expected = (mask(rows), mask(a), mask(b))
        if layout == 1:
            require(struct.unpack("<3Q", proof) == expected, "standpoint")
        else:
            require(diagram(proof) == expected, "diagram")
            search += sum(nodes(col) for col in (rows, a, b))
            visited += 2 * ((len(proof) - 3) // 3)
    return search, 64 + visited


def exclusions(q, method, proof):
    probes = applied = checked = 0
    require(len(proof) == q.size, "missing disposition")
    for i, reason in enumerate(proof):
        reasons = q.reasons(i)
        rules = [r for r in (4, 2, 1) if method & r and (r != 4 or q.condition)]
        available = [r for r in rules if r in reasons]
        if available:
            require(reason == available[0], "false exclusion or probe order")
            probes += 1 + rules.index(reason)
            checked += {4: 1, 2: 3, 1: 2}[reason]
        else:
            require(reason == ord("-" if reasons else "+"), "bad forward result")
            applied += 1
            probes += len(rules)
            checked += 6
    return probes, applied, checked


def split_score(values):
    # Enumerate cuts of the observed symbols. Unobserved values never
    # affect either count. A constant outcome cannot split the records.
    symbols = sorted(set(values))
    return min(
        abs(len(values) - 2 * sum(symbols.index(value) in chosen for value in values))
        for chosen in (
            {i for i in range(len(symbols)) if pattern & (1 << i)}
            for pattern in range(1 << (len(symbols) - 1))
        )
    )


def inspect(q, method, shared, proof, answer, cache):
    fields = q.outcomes()
    known = set()
    width = (1, 2, *q.dimensions)
    check = deliver = search = 0

    def visits(f, ids):
        charged = len(ids)
        for i in ids:
            key = (q.view, f, i)
            if key not in cache:
                charged += 1
            if shared:
                cache.add(key)
        return charged

    scores = {
        f: split_score(list(v.values())) if method == 3 else 0
        for f, v in fields.items()
    }
    if proof:
        search = 4
        if method == 3:
            for f, values in fields.items():
                search += visits(f, values) + (1 << (width[f] - 1)) - 1
                # Each inversion takes one comparison. Include a final
                # successful comparison unless this is a new minimum.
                earlier = [scores[j] for j in fields if j < f]
                search += sum(s > scores[f] for s in earlier) + any(
                    s <= scores[f] for s in earlier
                )
    order = sorted(
        fields,
        key=lambda f: (scores[f], f),
    )
    while proof:
        n = proof[0]
        piece = proof[1 : 1 + n]
        proof = proof[1 + n :]
        require(len(piece) == n and n >= 3, "truncated disposition")
        field, tag = piece[:2]
        require(order and order.pop(0) == field and field not in known, "field order")
        values = fields[field]
        known.add(field)
        check += n
        deliver += 1
        search += 1
        if method == 2 and width[field] < len(values):
            require(
                piece[1:] == bytes([3, width[field]])
                and len(set(values.values())) <= width[field],
                "unsupported bound",
            )
        elif method and len(set(values.values())) < len(values):
            require(tag == 2 and len(piece) == 4, "missing overlap")
            check += 2
            i, j = piece[2:]
            require(i != j and values[i] == values[j], "false overlap")
            prefix = [k for k in values if k <= j]
            require(
                i < j and len({values[k] for k in prefix[:-1]}) == len(prefix) - 1,
                "later overlap",
            )
            search += visits(field, prefix)
        else:
            require(tag == 1 and piece[2:] == bytes(values.values()), "missing outcome")
            search += visits(field, values)
            check += len(values)
    state, kind, value = q.identify(known)
    require(answer == state, "invalid price, tie, incumbent or impossibility")
    return search, check + q.size + len(q.rows), deliver, kind, value


def audit(raw, queries, key, cap):
    op, domain, method, shared, grant, _ = key
    *ledger, operation, m, mode, stop = LEDGER.unpack_from(raw)
    require((operation, m, mode) == (op, method, shared) and stop in (0, 1), "binding")
    require(sum(ledger) == grant, "grant")
    required = [0, 0, 0, 0, 0, 1]
    pos = LEDGER.size
    expected = [
        (q, t, response)
        for q in queries[domain]
        for t, response in enumerate(q.requested(op))
    ]
    checked = []
    families = {}
    cache = set()
    for q, topic, (kind, value) in expected:
        if pos == len(raw):
            break
        require(
            raw[pos : pos + HEADER.size] == q.binding, "stale or foreign complement"
        )
        t, n = struct.unpack_from("<BH", raw, pos + HEADER.size)
        require(t == topic, "different judgment")
        pos += HEADER.size + 3
        proof = raw[pos : pos + n]
        pos += n
        length = raw[pos]
        result = raw[pos + 1 : pos + 1 + length]
        pos += 1 + length
        require(len(result) == length, "short answer")
        required[0] += 1
        required[3] += HEADER.size + n
        required[4] += HEADER.size + (n if op != 3 else 0)
        required[5] += 1
        if op == 0:
            require(proof == bytes(q.rows), "wrong preimage")
            require(
                result
                == (q.supports() if not topic else struct.pack("<Q", mask(q.rows))),
                "support or family",
            )
            required[1] += 1
            if not shared or not topic:
                required[1] += [
                    q.size,
                    q.dimensions[0],
                    q.dimensions[0] + q.size + nodes(q.rows),
                ][method]
            required[4] += q.size + (len(q.rows) if topic == 0 else 0)
            value = int.from_bytes(result, "little") if topic else result.hex()
            if q.condition == 0 and topic == 1:
                families[q.view] = value
        elif op == 1:
            search, forward, check = exclusions(q, method, proof)
            require(result == struct.pack("<Q", value), "exclusion set")
            value = int.from_bytes(result, "little")
            required[1] += search
            required[2] += forward
            required[4] += check
        elif op == 2:
            search, check = coverage(q, topic, method, shared, proof, result)
            required[1] += search
            required[4] += check
            value = "yes" if result == b"\xff" else "no"
        else:
            search, check, delivery, kind, value = inspect(
                q, method, shared, proof, result, cache
            )
            required[1] += search
            required[4] += check
            required[5] += delivery
            if kind in ("conditional-witness", "unfinished"):
                require(stop and pos == len(raw), "open minimum")
        checked.append(
            {
                "judgment": q.identity(topic),
                "kind": kind,
                "answer": value,
                "checked": kind != "unfinished",
            }
        )
    require(pos == len(raw), "trailing bytes")
    if stop:
        require(
            grant < cap
            and (
                len(checked) < len(expected)
                or checked[-1]["kind"] in ("conditional-witness", "unfinished")
            ),
            "false stop",
        )
        require(
            all(a >= b for a, b in zip(ledger[:6], required, strict=True))
            and ledger[5] == required[5],
            "undercharge",
        )
    else:
        require(len(checked) == len(expected), "incomplete")
        require(ledger[:6] == required, ("wrong charges", key, ledger, required))
    return checked, ledger, families
