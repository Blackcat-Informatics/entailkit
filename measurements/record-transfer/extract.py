# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Extract the CC0 quantity, rank and qualifier from the pinned item."""

import json
import sys
from pathlib import Path


def select(data):
    entity = json.loads(data)["entities"]["Q64"]
    if entity["lastrevid"] != 2588324191:
        raise ValueError("unexpected Wikidata revision")
    by_year = {}
    for claim in sorted(entity["claims"]["P1082"], key=lambda c: c["id"]):
        times = claim.get("qualifiers", {}).get("P585", [])
        if len(times) != 1 or times[0]["snaktype"] != "value":
            continue
        when = times[0]["datavalue"]["value"]
        if when["calendarmodel"] != "http://www.wikidata.org/entity/Q1985727":
            continue
        year = int(when["time"][:5])
        if when["precision"] < 9 or year not in range(2018, 2026):
            continue
        amount = claim["mainsnak"]["datavalue"]["value"]
        if amount["unit"] != "1":
            raise ValueError("population needs a dimensionless quantity")
        by_year.setdefault(
            year,
            {
                "statement": claim["id"],
                "population": int(amount["amount"]),
                "year": year,
                "rank": claim["rank"],
            },
        )
    return sorted(by_year.values(), key=lambda row: row["statement"])


if __name__ == "__main__":
    print(json.dumps(select(Path(sys.argv[1]).read_bytes()), indent=2, sort_keys=True))
