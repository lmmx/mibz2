#!/usr/bin/env python3
"""The frozen rule of bench-heavy-tail-huff-i9 (README.md): `python3 score.py RUNS.jsonl`.

wide over narrow at each (corpus, threads): the geometric mean of the paired rounds' wall
ratios, with a 95% Student t interval on their logarithms. PASS needs an executable faster
beyond noise at 10 threads, no executable slower beyond noise anywhere, and no Wikidata or
text cell slower beyond noise. A failed run or a pair whose hashes disagree is INVALID."""

import json
import math
import sys
from collections import defaultdict

T95 = {4: 2.776, 5: 2.571, 7: 2.365, 9: 2.262, 11: 2.201, 13: 2.160, 15: 2.131, 19: 2.093}
EXECUTABLES = ("cargo-x3", "clippy-driver-x6")
PRIMARY = ("wikidata", "text")
THREADS = (1, 10)


def ratio(wide, narrow, where):
    logs = []
    for rnd in sorted(set(wide) & set(narrow)):
        if wide[rnd]["hash"] != narrow[rnd]["hash"]:
            sys.exit(f"INVALID: hashes disagree on {where}, round {rnd}")
        logs.append(math.log(wide[rnd]["wall"] / narrow[rnd]["wall"]))
    n = len(logs)
    if n < 5:
        sys.exit(f"INVALID: {where}: {n} pairs")
    mean = sum(logs) / n
    sd = math.sqrt(sum((v - mean) ** 2 for v in logs) / (n - 1))
    half = T95[max(k for k in T95 if k <= n - 1)] * sd / math.sqrt(n)
    return math.exp(mean - half), math.exp(mean), math.exp(mean + half), n


def main(paths):
    runs = defaultdict(dict)
    for path in paths:
        for line in open(path):
            r = json.loads(line)
            arm = r["arm"].split("@", 1)[0]
            if r.get("err") or r.get("termination", "success") != "success":
                sys.exit(f"INVALID: {arm} {r.get('corpus')} t={r.get('threads')}: {r.get('err')}")
            runs[arm, r["corpus"], r["threads"]][r["round"]] = r
    gain = False
    slower = False
    for corpus in EXECUTABLES + PRIMARY:
        for t in THREADS:
            where = f"{corpus} at {t} thread{'s' if t > 1 else ''}"
            lo, est, hi, n = ratio(runs["wide", corpus, t], runs["narrow", corpus, t], where)
            slower |= lo > 1.0
            gain |= corpus in EXECUTABLES and t == 10 and hi < 1.0
            word = "SLOWER" if lo > 1.0 else "faster" if hi < 1.0 else "level"
            print(f"{where}: wide / narrow {est:.4f} [{lo:.4f}, {hi:.4f}] n={n} {word}")
    print("PASS" if gain and not slower else "FAIL")


if __name__ == "__main__":
    main(sys.argv[1:])
