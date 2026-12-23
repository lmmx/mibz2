#!/usr/bin/env python3
"""Frozen scorer (PREDICTIONS.md): score.py RUNS.jsonl, or score.py --selftest."""
import collections
import json
import math
import random
import sys

PRIMARY = "wikidata-x4", "wikidata-distinct-1200"
CODE = ("json",)


def ratio(rows, name, build, arm, metric="api_ms"):
    """Paired log ratio to the two base runs of the round: (geometric mean, low, high)."""
    by = collections.defaultdict(dict)
    for r in rows:
        if r["input"] == name and r["build"] == build:
            by[r["round"]][r["arm"]] = math.log(r[metric])
    d = [v[arm] - (v["base"] if arm == "base2" else (v["base"] + v["base2"]) / 2) for v in by.values() if len(v) == 4]
    if len(d) < 6:
        return None
    g = random.Random(1)
    m = sorted(sum(g.choices(d, k=len(d))) / len(d) for _ in range(5000))
    return math.exp(sum(d) / len(d)), math.exp(m[125]), math.exp(m[4874])


def judge(t):
    """t[(input, build, arm)] = (mean, low, high) of the call time."""
    inputs = sorted({k[0] for k in t})
    guards = [i for i in inputs if i not in PRIMARY + CODE]

    def unharmed(arm):
        return all(t[i, "default", arm][1] <= 1 for i in PRIMARY) and all(
            t[i, "default", arm][0] <= 1.015 or t[i, "default", arm][1] <= 1 for i in guards)

    one = unharmed("one") and all(t[i, b, "one"][2] < 1 for i in CODE for b in ("default", "jcc32"))
    d = "wikidata-distinct-1200"
    both = unharmed("both") and t[d, "default", "both"][2] < 1 and t[d, "jcc32", "both"][0] < 1
    return ("ADOPT ONE CONSTRUCTION" if one else "ONE CONSTRUCTION NOT SHOWN",
            "ADOPT CAP 0.30" if both else "CAP 0.30 NOT SHOWN")


def selftest():
    names = PRIMARY + CODE + ("text-x8", "rust")
    flat = {(i, b, a): (1.0, 0.99, 1.01) for i in names for b in ("default", "jcc32") for a in ("one", "both")}
    assert judge(flat) == ("ONE CONSTRUCTION NOT SHOWN", "CAP 0.30 NOT SHOWN")
    good = dict(flat)
    for b in ("default", "jcc32"):
        for i in CODE:
            good[i, b, "one"] = (0.93, 0.91, 0.95)
        good[PRIMARY[1], b, "both"] = (0.97, 0.96, 0.98)
    assert judge(good) == ("ADOPT ONE CONSTRUCTION", "ADOPT CAP 0.30")
    for bad in (PRIMARY[0], "text-x8"):
        harmed = dict(good)
        harmed[bad, "default", "one"] = harmed[bad, "default", "both"] = (1.03, 1.02, 1.04)
        assert judge(harmed) == ("ONE CONSTRUCTION NOT SHOWN", "CAP 0.30 NOT SHOWN")
    print("score.py: self-test passed")


def main():
    if sys.argv[1] == "--selftest":
        return selftest()
    rows = [json.loads(line) for line in open(sys.argv[1])]
    t = {}
    for name in sorted({r["input"] for r in rows}):
        for build in ("default", "jcc32"):
            for arm in ("base2", "one", "both"):
                v = ratio(rows, name, build, arm)
                if v is None:
                    print("INCOMPLETE", name, build, arm)
                    return
                t[name, build, arm] = v
                rss = ratio(rows, name, build, arm, "rss_kb")
                cpu = ratio(rows, name, build, arm, "cpu_ms")
                print(f"{name:24} {build:8} {arm:6} call {v[0]:.4f} [{v[1]:.4f}, {v[2]:.4f}]  cpu {cpu[0]:.4f}  rss {rss[0]:.4f}")
    print(*judge(t), sep="\n")


if __name__ == "__main__":
    main()
