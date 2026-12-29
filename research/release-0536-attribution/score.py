#!/usr/bin/env python3
"""Layout check and frozen score of the attribution experiment (README.md).

score.py layout BASE CANDIDATE CORRECTED   function addresses; exit 1 if not as registered
score.py score RUNS.jsonl                  the frozen verdict
score.py selftest
"""

import json
import math
from pathlib import Path
import re
import statistics
import subprocess
import sys

ARMS = ("base", "base2", "candidate", "candidate2", "corrected")
ROUNDS = 60
T95 = 2.0009953781  # two-sided 95% Student-t, 59 degrees of freedom
GATE_LO = 1.0078  # the failed cell's lower 95% limit (evidence 59c7d4b6)


def functions(path):
    out = subprocess.run(
        ["nm", "-S", "--defined-only", path], capture_output=True, text=True, check=True
    ).stdout
    table = {}
    for line in out.splitlines():
        part = line.split()
        if len(part) == 4 and part[2] in "tT":
            # the crate hashes in a symbol change with the source; the rest of its name does not
            name = re.sub(r"17h[0-9a-f]{16}E|Cs[0-9A-Za-z]+_", "", part[3])
            table.setdefault(name, []).append((int(part[0], 16), int(part[1], 16)))
    return {name: sorted(found) for name, found in table.items()}


def moved(base, other):
    """Bytes of code by distance moved from `_start`, and the functions resized."""
    b0, o0 = base["_start"][0][0], other["_start"][0][0]
    by, resized = {}, []
    for name, places in base.items():
        theirs = other.get(name, [])
        if len(theirs) != len(places):
            resized.append(name)
            continue
        for (a, n), (c, m) in zip(places, theirs):
            d = (c - o0) - (a - b0)
            by[d] = by.get(d, 0) + n
            if n != m:
                resized.append(name)
    return by, resized


def layout(base, candidate, corrected):
    b = functions(base)
    far, grown = moved(b, functions(candidate))
    near, changed = moved(b, functions(corrected))
    print("candidate: bytes of code by distance moved", dict(sorted(far.items())), "resized", grown)
    print(
        "corrected: bytes of code by distance moved", dict(sorted(near.items())), "resized", changed
    )
    return sum(n for d, n in far.items() if d) > 1_000_000 and set(near) == {0} and not changed


def interval(logs):
    mean = statistics.fmean(logs)
    half = T95 * statistics.stdev(logs) / math.sqrt(len(logs))
    return mean, mean - half, mean + half


def score(rows):
    wall, outputs = {}, set()
    for r in rows:
        arm = r["arm"].rsplit("/ab-", 1)[-1]
        if (
            r.get("err")
            or r.get("termination") != "success"
            or r["corpus"] != "wikidata"
            or r["threads"] != 8
        ):
            return "INVALID", [
                f"unexpected or failed row: {r.get('corpus')} {r.get('threads')}T {arm}"
            ]
        if arm not in ARMS or (r["round"], arm) in wall:
            return "INVALID", [f"unexpected or duplicate arm {arm} in round {r['round']}"]
        wall[r["round"], arm] = math.log(r["wall"])
        outputs.add((r["hash"], r["out"]))
    if set(wall) != {(i, a) for i in range(ROUNDS) for a in ARMS} or len(outputs) != 1:
        return "INVALID", [f"{len(wall)} runs, {len(outputs)} distinct outputs"]
    per = [{a: wall[i, a] for a in ARMS} for i in range(ROUNDS)]
    for p in per:
        p["B"] = (p["base"] + p["base2"]) / 2
        p["C"] = (p["candidate"] + p["candidate2"]) / 2
    pairs = {
        "candidate / base": ("C", "B"),
        "corrected / base": ("corrected", "B"),
        "corrected / candidate": ("corrected", "C"),
        "base copy / base": ("base2", "base"),
        "candidate copy / candidate": ("candidate2", "candidate"),
    }
    got = {k: interval([p[a] - p[b] for p in per]) for k, (a, b) in pairs.items()}
    lines = ["%-27s %.4f [%.4f, %.4f]" % (k, *(math.exp(x) for x in v)) for k, v in got.items()]
    loss, fixed = got["candidate / base"], got["corrected / candidate"]
    copies = max(abs(got["base copy / base"][0]), abs(got["candidate copy / candidate"][0]))
    if loss[1] > 0 and copies >= loss[0]:
        verdict = "COPY EFFECT"
    elif loss[1] > 0:
        verdict = "PLACEMENT" if fixed[2] < 0 else "LOSS, NOT RECOVERED"
    elif loss[2] < math.log(GATE_LO):
        verdict = "NOT REPRODUCED"
    else:
        verdict = "UNRESOLVED"
    return verdict, lines


def selftest():
    def rows(**effect):
        return [
            {
                "arm": f"mibz2@/x/ab-{a}",
                "round": i,
                "corpus": "wikidata",
                "threads": 8,
                "termination": "success",
                "err": "",
                "hash": "h",
                "out": 1,
                "wall": 0.042 * (1 + effect.get(a, 0)) * (1 + 0.012 * math.sin(7 * i + 3 * k)),
            }
            for i in range(ROUNDS)
            for k, a in enumerate(ARMS)
        ]

    slow = {"candidate": 0.018, "candidate2": 0.018}
    for want, effect in (
        ("NOT REPRODUCED", {}),
        ("PLACEMENT", slow),
        ("LOSS, NOT RECOVERED", {**slow, "corrected": 0.018}),
        ("COPY EFFECT", {"candidate": 0.03}),
    ):
        got = score(rows(**effect))
        assert got[0] == want, (want, got)
    assert score(rows()[:-1])[0] == "INVALID"
    bad = rows()
    bad[3]["hash"] = "other"
    assert score(bad)[0] == "INVALID"
    print("score.py: self-test passed")


if __name__ == "__main__":
    mode = sys.argv[1]
    if mode == "layout":
        sys.exit(0 if layout(*sys.argv[2:5]) else 1)
    if mode == "score":
        found, detail = score(
            [json.loads(x) for x in Path(sys.argv[2]).read_text().splitlines() if x.strip()]
        )
        print("\n".join(detail))
        print(f"VERDICT={found}")
        sys.exit(found == "INVALID")
    selftest()
