#!/usr/bin/env python3
"""The rule of bench-wide-symbol-front-i9 (README.md): `python3 score.py RUNS.jsonl [...]`.

wide-whole over base-whole at each (corpus, threads): the geometric mean of the paired rounds'
ratios of `api_s`, the time of the decode_parallel call, with a 95% Student t interval on their
logarithms. `wall`, which adds reading the file and hashing the output, is printed beside it.
"""

import json
import math
import sys
from collections import defaultdict

ROUNDS = 16
T95 = 2.131  # 15 degrees of freedom
THREADS = (4, 10, 20)
GAIN = ("wide-exe", "wide-lib")  # the whole interval below 1
SOURCE = ("wide-source",)  # no loss beyond noise; its gain is claimed only where shown
PRIMARY = ("wikidata-x4", "wikidata", "text")  # no loss beyond noise
SECONDARY = {"runs": 1.05}  # PERFORMANCE-POLICY section 2, rule 3
CORPORA = (*GAIN, *SOURCE, *PRIMARY, *SECONDARY)


def ratio(a, b, key):
    logs = [math.log(a[r][key] / b[r][key]) for r in sorted(a)]
    m = sum(logs) / ROUNDS
    var = sum((v - m) ** 2 for v in logs) / (ROUNDS - 1)
    half = T95 * math.sqrt(var / ROUNDS)
    return math.exp(m - half), math.exp(m), math.exp(m + half)


def judge(corpus, lo, est, hi):
    if corpus in GAIN:
        return hi < 1.0
    if corpus in SECONDARY:
        return lo <= 1.0 or est <= SECONDARY[corpus]
    return lo <= 1.0


def main(paths):
    runs = defaultdict(dict)
    for p in paths:
        with open(p) as f:
            for line in f:
                r = json.loads(line)
                arm = r["arm"].split("@", 1)[0]
                if r.get("err") or r.get("termination", "success") != "success":
                    sys.exit(f"INVALID: {arm} {r.get('corpus')} t={r.get('threads')}: {r.get('err')}")
                cell = runs[arm, r["corpus"], r["threads"]]
                if r["round"] in cell:
                    sys.exit(f"INVALID: {arm} {r['corpus']} t={r['threads']} round {r['round']} twice")
                cell[r["round"]] = r
    failed = []
    for corpus in CORPORA:
        for t in THREADS:
            a, b = runs["wide-whole", corpus, t], runs["base-whole", corpus, t]
            if set(a) != set(b) or len(a) != ROUNDS:
                sys.exit(f"INVALID: {corpus} at {t}: {len(a)} and {len(b)} rounds, not {ROUNDS} pairs")
            if len({r["hash"] for r in (*a.values(), *b.values())}) != 1:
                sys.exit(f"INVALID: hashes disagree on {corpus} at {t}")
            lo, est, hi = ratio(a, b, "api_s")
            wall = ratio(a, b, "wall")
            ok = judge(corpus, lo, est, hi)
            if not ok:
                failed.append((corpus, t))
            note = "ok" if ok else "FAILS"
            if corpus in SOURCE and hi < 1.0:
                note += ", a gain"
            print(
                f"{corpus:12} {t:2} threads: {est:.4f} [{lo:.4f}, {hi:.4f}] {note}"
                f"   (wall {wall[1]:.4f} [{wall[0]:.4f}, {wall[2]:.4f}])"
            )
    if not failed:
        print("PASS")
    elif all(c in PRIMARY for c, _ in failed):
        print("PRIMARY LOSS: section 2 allows one repeat; the same cell failing again is a FAIL")
    else:
        print("FAIL")


if __name__ == "__main__":
    main(sys.argv[1:])
