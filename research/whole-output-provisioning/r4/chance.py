#!/usr/bin/env python3
"""chance.py R3-ROWS [N]: how often README.md's rule gives each class when the truth is known.

Each cell's round-to-round spread is the largest that `bench-output-reuse-i9` had there between two
arms (its default build, on the i9; a 4-thread cell takes its 10-thread corpus's). `ratio` is
replaced by a draw of the plan's rounds about the true ratio; everything after it is score.py's own.
"""

import json
import math
import random
import statistics as st
import sys
from collections import Counter

import score


def spreads(path: str) -> dict:
    rows = [r for r in map(json.loads, open(path)) if r["build"] == "default"]
    g, out = score.group(rows), {}
    for (_, cell), d in g.items():
        rounds = sorted({k[0] for k in d})
        for f in (score.first, score.call, score.once_each):
            out[cell, f.__name__] = max(
                st.stdev(math.log(f(d[r, a]) / f(d[r, "0"])) for r in rounds)
                for a in {k[1] for k in d} - {"0"}
            )
    for few, cell in zip(score.FEW, ("wikidata-x4", "mixed", "text")):
        out |= {(few, f): v for (c, f), v in list(out.items()) if c == cell}
    return out | {(c, "alone"): v for (c, f), v in out.items() if f == "call"}


def main() -> None:
    sd, draws, rng = spreads(sys.argv[1]), int((sys.argv[2:] or ["2000"])[0]), random.Random(5)
    cells = {c: {(r, "x"): c for r in range(score.ROUNDS[c])} for c in score.WANT}
    g = {("default", c): d for c, d in cells.items()}

    def run(says: str, true) -> None:
        def ratio(d: dict, arm: str, f, base: str = "") -> tuple:
            c = d[0, "x"]
            n = score.ROUNDS[c]
            if f.__name__ == "<lambda>":
                return 1.0, 1.0, 1.0  # memory
            x = [
                math.log(true(c, arm, f.__name__)) + rng.gauss(0, sd[c, f.__name__])
                for _ in range(n)
            ]
            m, h = st.fmean(x), score.t_crit(n - 1, 0.025) * st.stdev(x) / math.sqrt(n)
            return math.exp(m), math.exp(m - h), math.exp(m + h)

        score.ratio = ratio
        seen: dict = {}
        for _ in range(draws):
            for q, cls, _why in score.classify(g):
                seen.setdefault(q, Counter())[cls] += 1
        print(f"\n{says}")
        for q, k in seen.items():
            if q != "peak RSS":
                print(f"  {q}: " + ", ".join(f"{c} {v / draws:.1%}" for c, v in k.most_common()))

    score.st = type("st", (), {"median": staticmethod(lambda _: 0)})  # (memory rows: none here)
    run("no arm differs from 0.5.35", lambda *_: 1.0)
    run("every arm 3% slower everywhere", lambda *_: 1.03)
    run(
        "every arm 5% slower on Wikidata alone",
        lambda c, *_: 1.05 if "wiki" in c or "x4," in c else 1.0,
    )
    run("every arm 30% slower on small-32 alone", lambda c, *_: 1.3 if c == "small-32" else 1.0)
    run("PREDICTIONS.md's figures", predicted)


def predicted(cell: str, arm: str, f: str) -> float:
    if arm in ("api", "once") or f == "first":
        return 1.0
    if f == "once_each":
        return {"mixed, 4 threads": {"into": 0.93, "plain": 0.97}}.get(cell, {}).get(arm) or (
            0.93 if arm == "plain" and cell == "smallest first" else 0.81
        )
    later = {"wikidata-x4": 0.855, "wikidata-distinct-1200": 0.895, "small-32": 0.85, "text-x8": 0.93,
             "text": 0.93, "random": 0.95, "x4, 4 threads": 0.96, "text, 4 threads": 0.97}  # fmt: skip
    return later[cell] if arm != "bare" else 1.11


if __name__ == "__main__":
    main()
