# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Fetch a subtree source of README.md from a public mirror of Wikidata.

    python3 -B fetch_subtree.py OUT [ROOT [ENDPOINT]]

`ROOT` is the number of the item at the root of the subtree. Without it
the root is musical instrument, Q34379. `ENDPOINT` is the address of a
SPARQL service of Wikidata. Without it the service is a public mirror.

The data of Wikidata is under CC0. The output states the query texts, the
day of the run and the counts before and after the cut. An existing file is
not overwritten.
"""

from collections import Counter
import datetime
import hashlib
import http.client
import json
from pathlib import Path
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ENDPOINT = "https://qlever.dev/api/wikidata"
# The client name carries no contact details.
AGENT = "withdrawal-regimes-measurement/0.0"
ROOT = 34379
CLASSES = 1024
STATEMENTS = 4096
# The seconds between two requests. The query service of Wikidata admits
# one request in a minute while it limits its clients.
PAUSE = 65
# The times a request is made before a refusal for its rate ends the run.
ATTEMPTS = 8
# The service declares no prefix of its own, so every query states both.
PREFIXES = (
    "PREFIX wd: <http://www.wikidata.org/entity/>\n"
    "PREFIX wdt: <http://www.wikidata.org/prop/direct/>\n"
)
ITEM = re.compile(r"http://www\.wikidata\.org/entity/Q([1-9][0-9]*)")



def queries(root):
    """The three queries of the subtree below the item numbered `root`."""
    return {
        "classes": (
            PREFIXES + "SELECT DISTINCT ?class WHERE {\n"
            f"  ?class wdt:P279* wd:Q{root} .\n"
            "}"
        ),
        # A direct subclass of a class below the root is itself below the
        # root, so the lower end needs no path of its own.
        "subclasses": (
            PREFIXES + "SELECT DISTINCT ?sub ?super WHERE {\n"
            f"  ?super wdt:P279* wd:Q{root} .\n"
            "  ?sub wdt:P279 ?super .\n"
            "}"
        ),
        "instances": (
            PREFIXES + "SELECT DISTINCT ?item ?class WHERE {\n"
            f"  ?class wdt:P279* wd:Q{root} .\n"
            "  ?item wdt:P31 ?class .\n"
            "}"
        ),
    }


class FetchError(Exception):
    """An answer that cannot be used."""


def ask(endpoint, name, query, variables):
    """The rows of one query as tuples of item numbers, and the count of
    rows dropped because an end is not an item."""
    url = endpoint + "?" + urllib.parse.urlencode({"query": query})
    request = urllib.request.Request(url, headers={
        "User-Agent": AGENT,
        "Accept": "application/sparql-results+json",
    })
    for attempt in range(ATTEMPTS):
        try:
            with urllib.request.urlopen(request, timeout=300) as response:
                body = response.read()
            break
        except urllib.error.HTTPError as error:
            # The service asks a client that it limits to come again later.
            if error.code != 429 or attempt == ATTEMPTS - 1:
                raise FetchError(f"{name}: {error}") from error
            time.sleep(PAUSE)
        except (urllib.error.URLError, http.client.HTTPException) as error:
            # An answer that is cut short ends the run as a refused one does.
            raise FetchError(f"{name}: {error!r}") from error
    try:
        bindings = json.loads(body)["results"]["bindings"]
    except (ValueError, KeyError) as error:
        tail = body[-2000:].decode(errors="replace")
        raise FetchError(
            f"{name}: the answer of {len(body)} bytes is not whole JSON "
            f"results; it ends: {tail}"
        ) from error
    rows, other = set(), 0
    for binding in bindings:
        found = [ITEM.fullmatch(binding[variable]["value"])
                 for variable in variables]
        if all(found):
            rows.add(tuple(int(match.group(1)) for match in found))
        else:
            other += 1
    return rows, other


def source(root, endpoint):
    """The text of the source file and its counts."""
    day = datetime.datetime.now(datetime.timezone.utc).date().isoformat()
    texts = queries(root)
    class_rows, other_classes = ask(
        endpoint, "classes", texts["classes"], ("class",))
    time.sleep(PAUSE)
    subclass_rows, other_subclasses = ask(
        endpoint, "subclasses", texts["subclasses"], ("sub", "super"))
    time.sleep(PAUSE)
    instance_rows, other_instances = ask(
        endpoint, "instances", texts["instances"], ("item", "class"))
    classes = sorted(number for (number,) in class_rows)
    if root not in classes:
        raise FetchError("the classes do not hold the root")
    kept = [root] + [number for number in classes if number != root]
    kept = set(kept[:CLASSES])
    # Statements with an end outside the classes of the first query would
    # show that the three answers do not describe one graph.
    known = set(classes)
    stray = [row for row in subclass_rows
             if row[0] not in known or row[1] not in known]
    stray += [row for row in instance_rows if row[1] not in known]
    if stray:
        raise FetchError(f"{len(stray)} statements name no listed class")
    subclasses = sorted(
        (sub, above) for sub, above in subclass_rows
        if sub in kept and above in kept
    )
    of_kept = sorted(row for row in instance_rows if row[1] in kept)
    instances = of_kept[:STATEMENTS]
    if not instances:
        raise FetchError("the slice holds no instance statement")
    counts = Counter(number for _, number in instances)
    withdrawn = min(counts, key=lambda number: (-counts[number], number))
    asked = min(item for item, number in instances if number == withdrawn)
    facts = {
        "classes below the root": (len(classes), len(kept)),
        "subclass statements": (len(subclass_rows), len(subclasses)),
        "instance statements": (len(instance_rows), len(instances)),
        "instance statements of kept classes": (len(of_kept), len(instances)),
        "rows dropped as not between items (classes, subclasses, instances)": (
            f"{other_classes}, {other_subclasses}, {other_instances}"),
        "withdrawn class": f"Q{withdrawn} with {counts[withdrawn]} statements",
        "asked item": f"Q{asked}",
    }
    header = [
        "SPDX-License-Identifier: CC0-1.0",
        "A slice of Wikidata, which is under CC0.",
        f"Endpoint: {endpoint}",
        f"Day of the run (UTC): {day}",
    ]
    for name, text in texts.items():
        header.append(f"Query for the {name}:")
        header.extend(text.splitlines())
    header.append("Counts before and after the cut:")
    for name, value in facts.items():
        if isinstance(value, tuple):
            value = (f"{value[0]} before, {value[1]} after"
                     if isinstance(value[0], int) else value[0])
        header.append(f"{name}: {value}")
    lines = [f"# {line}" for line in header]
    lines += [f"rule Q{above} Q{sub}" for sub, above in subclasses]
    lines += [
        f"claim {'withdrawn' if number == withdrawn else 'kept'} "
        f"Q{number} Q{item}"
        for item, number in instances
    ]
    lines.append(f"ask Q{root} Q{asked}")
    return "\n".join(lines) + "\n", header


def main(arguments):
    """Runs the command line and returns its status."""
    if len(arguments) not in (1, 2, 3) or not all(
            number.isdigit() for number in arguments[1:2]):
        print("usage: fetch_subtree.py OUT [ROOT [ENDPOINT]]", file=sys.stderr)
        return 2
    path = Path(arguments[0])
    root = int(arguments[1]) if len(arguments) > 1 else ROOT
    endpoint = arguments[2] if len(arguments) > 2 else ENDPOINT
    try:
        if path.exists():
            raise FetchError(f"{path} exists")
        text, header = source(root, endpoint)
        with open(path, "x", encoding="utf-8") as out:
            out.write(text)
    except (FetchError, OSError) as error:
        print(f"fetch_subtree: {error}", file=sys.stderr)
        return 1
    print("\n".join(header))
    print(f"SHA-256: {hashlib.sha256(text.encode()).hexdigest()}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
