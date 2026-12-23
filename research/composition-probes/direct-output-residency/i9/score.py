#!/usr/bin/env python3
"""Judge bench-output-residency-i9 by the rule in README.md, frozen before any i9 data.

score.py judge DIR     the returned run
score.py selftest      the rule on made-up cells
"""

import csv
import json
import math
import statistics as st
import sys
from pathlib import Path

ARMS, ROUNDS = [0, 10, 110, 210, 310], 40
WIKI = ["wikidata-x4", "distinct-1200"]
GUARDS = ["text-x8", "text", "random"]
T975 = 2.0227  # 39 degrees of freedom


def ratio(a, b):
    """Paired geometric mean of a/b with its 95% interval."""
    q = [math.log(x / y) for x, y in zip(a, b)]
    m, h = st.mean(q), T975 * st.stdev(q) / len(q) ** 0.5
    return tuple(math.exp(v) for v in (m, m - h, m + h))


def cells(path):
    got = {}
    for line in Path(path).read_text().splitlines():
        r = json.loads(line)
        key = (r["corpus"], r["arm"], r["round"])
        assert key not in got and r["workers"] == 10, f"unexpected row {key}"
        got[key] = r
    want = {(c, a, i) for c in WIKI + GUARDS for a in ARMS for i in range(1, ROUNDS + 1)}
    assert set(got) == want, f"{len(want - set(got))} rows missing, {len(set(got) - want)} extra"
    col = lambda c, a, k: [got[c, a, i][k] for i in range(1, ROUNDS + 1)]  # noqa: E731
    out = {}
    for c in WIKI + GUARDS:
        for a in ARMS:
            out[c, a] = {
                "ms": st.median(col(c, a, "ms")),
                "cpu": st.median(x + y for x, y in zip(col(c, a, "user"), col(c, a, "sys"))),
                "vs0": ratio(col(c, a, "ms"), col(c, 0, "ms")) if a else (1, 1, 1),
                "vs10": ratio(col(c, a, "ms"), col(c, 10, "ms")) if a != 10 else (1, 1, 1),
            }
    return out


def verdict(d):
    """(arm R's class, arm O's class) from the default build."""
    r = [d[c, 10]["vs0"] for c in WIKI]
    guard = [c for c in GUARDS if d[c, 10]["vs0"][1] > 1 and d[c, 10]["vs0"][0] > 1.015]
    if any(x[1] > 1 for x in r):
        first = "SLOWER"
    elif all(x[2] < 1 for x in r):
        first = f"GUARD FAILED {guard}" if guard else "GAIN"
    else:
        first = "NOT ESTABLISHED"
    ok = [
        a
        for a in (110, 210, 310)
        if d[WIKI[0], a]["vs10"][2] < 1
        and d[WIKI[1], a]["vs10"][0] <= 1
        and not any(d[c, a]["vs10"][1] > 1 and d[c, a]["vs10"][0] > 1.015 for c in GUARDS)
    ]
    if not ok:
        return first, "STOP"
    best = min(d[WIKI[0], a]["vs10"][0] for a in ok)
    return first, f"ADVANCE {next(a for a in ok if d[WIKI[0], a]['vs10'][0] <= best + 0.003)}"


def judge(o):
    f = lambda t: "{:.4f} [{:.4f}, {:.4f}]".format(*t)  # noqa: E731
    for b in ("default", "jcc32"):
        d = cells(o / f"{b}.jsonl")
        print(
            f"\n## {b}\n\n| corpus | arm | call ms | CPU ms | against shipped | against arm 10 |\n|---|--:|--:|--:|---|---|"
        )
        for (c, a), v in d.items():
            print(
                f"| {c} | {a} | {v['ms']:.1f} | {v['cpu']:.0f} | {f(v['vs0'])} | {f(v['vs10'])} |"
            )
        if b == "default":
            res = verdict(d)
    print("\n## Counters (Wikidata x4, 8 calls a process, median of 3) and peak RSS\n")
    for a in ARMS:
        ev = {}
        for p in sorted(o.glob(f"perf-{a}-*.csv")):
            for row in csv.reader(p.read_text().splitlines()):
                if len(row) > 2 and row[0].isdigit():
                    ev.setdefault(row[2], []).append(int(row[0]))
        print(
            a,
            {k: round(st.median(v) / 8 / 932) for k, v in ev.items()} or "no counters",
            "per Open block",
        )
    rss = [json.loads(x) for x in (o / "rss.jsonl").read_text().splitlines() if x.startswith("{")]
    for a in ARMS:
        print(a, "peak RSS MiB", [round(r["hwm_kb"] / 1024) for r in rss if r["arm"] == a])
    print(f"\nARM R: {res[0]}\nARM O: {res[1]}")


def selftest():
    base = {
        (c, a): {"vs0": (1, 0.99, 1.01), "vs10": (1, 0.99, 1.01)}
        for c in WIKI + GUARDS
        for a in ARMS
    }
    assert verdict(base) == ("NOT ESTABLISHED", "STOP")
    d = {k: dict(v) for k, v in base.items()}
    for c in WIKI:
        d[c, 10]["vs0"] = (0.98, 0.97, 0.99)
        d[c, 210]["vs10"] = (0.985, 0.98, 0.99)
        d[c, 310]["vs10"] = (0.984, 0.98, 0.99)
    assert verdict(d) == ("GAIN", "ADVANCE 210")
    d["text", 10]["vs0"] = (1.02, 1.01, 1.03)
    assert verdict(d)[0].startswith("GUARD FAILED")
    d[WIKI[1], 10]["vs0"] = (1.02, 1.01, 1.03)
    assert verdict(d)[0] == "SLOWER"
    m = ratio([2.0, 2.2] * 20, [1.0, 1.1] * 20)
    assert abs(m[0] - 2) < 1e-9 and m[1] <= 2 <= m[2]
    print("scorer rule: ok")


if __name__ == "__main__":
    selftest() if sys.argv[1] == "selftest" else judge(Path(sys.argv[2]))
