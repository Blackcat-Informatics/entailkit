# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Write the sources of accounts and their judgments into the case record.

    python3 -B record.py write TUNING EVALUATION ANSWERS
    python3 -B record.py check TUNING EVALUATION ANSWERS

TUNING and EVALUATION are the folders that sources.py writes, and ANSWERS
is the folder in which `study.py answers least` put the judgments of the
oracle on every file of both. `write` fills the splits, the strata, the
digests and the judgments of the sources of accounts, and leaves every other
field and the sources of cases.txt as they are. `check` compares them with
the record and exits with 1 when they differ. The program runs no arm.
"""

import hashlib
import json
from pathlib import Path
import sys

import sources
import study

RECORD = Path(__file__).resolve().parent.parent.parent / "architecture/research/case-indexed-readings.json"
PREFIX = "accounts_"


def judgments(source, answers):
    """The judgments of a source as the oracle answers them."""
    for line in answers:
        if line["policy"] not in study.PILOT:
            continue
        policy, after = line["policy"], line["id"].endswith(".after")
        head = f"{source}.{line['id']}"
        if line["kind"] == "reading":
            place = f"in the reading {line['reading']} ({' '.join(line['index'])})"
            asked = [(f"{head}.{policy}", f"What holds of {line['formula']} {place}?", line["status"])]
        else:
            place = f"over the {len(line['members'])} readings of {line['family']}"
            asked = [
                (
                    f"{head}.{side}.{policy}",
                    f"Does {side.replace('_', ' ')} of {line['formula']} hold {place}?",
                    line[side] if line["status"] == "judged" else line["status"],
                )
                for side in study.SIDES["family"]
            ]
        for name, question, answer in asked:
            if after:
                question = f"After the withdrawal, {question[0].lower()}{question[1:]}"
            yield {"id": name, "source": source, "contract": policy, "kind": "decision",
                   "question": question, "answer": answer}


def filled(case, folders, answers):
    """The record with its sources of accounts as the files state them."""
    names = {split: [] for split in folders}
    strata, digests, found = {}, {}, []
    for split, folder in folders.items():
        for name, (_, share, bridge, _) in sources.split_sources(split):
            names[split].append(name)
            digests[name] = hashlib.sha256((folder / f"{name}.txt").read_bytes()).hexdigest()
            if split == "evaluation":
                strata.setdefault((share, bridge), []).append(name)
            with open(answers / f"{name}.least.jsonl", encoding="utf-8") as lines:
                found += judgments(name, map(json.loads, lines))
    files = case["source_files"]
    return dict(
        case,
        splits={
            "tuning": [name for name in case["splits"]["tuning"] if not name.startswith(PREFIX)] + names["tuning"],
            "evaluation": [name for key in sorted(strata) for name in strata[key]],
            "strata": {f"share-{share}{'-bridge' if bridge else ''}": strata[share, bridge]
                       for share, bridge in sorted(strata)},
        },
        judgments=[held for held in case["judgments"] if not held["source"].startswith(PREFIX)] + found,
        source_files=dict(files, sha256={
            **{name: held for name, held in files["sha256"].items() if not name.startswith(PREFIX)}, **digests}),
    )


def written(case):
    """The text of the record, with each judgment on one line."""
    text = json.dumps(dict(case, judgments=[]), indent=1, ensure_ascii=False)
    lines = ",\n".join(f"  {json.dumps(held, ensure_ascii=False)}" for held in case["judgments"])
    return text.replace('\n "judgments": []', f'\n "judgments": [\n{lines}\n ]') + "\n"


def main(arguments):
    """Runs the command line and returns its status."""
    if len(arguments) != 4 or arguments[0] not in ("write", "check"):
        print(__doc__.strip(), file=sys.stderr)
        return 2
    tuning, evaluation, answers = map(Path, arguments[1:])
    text = RECORD.read_text(encoding="utf-8")
    case = filled(json.loads(text), {"tuning": tuning, "evaluation": evaluation}, answers)
    new = written(case)
    if arguments[0] == "write":
        RECORD.write_text(new, encoding="utf-8")
    print(json.dumps({"tuning": len(case["splits"]["tuning"]), "evaluation": len(case["splits"]["evaluation"]),
                      "judgments": len(case["judgments"]), "same": new == text}))
    return int(arguments[0] == "check" and new != text)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
