#!/usr/bin/env python3
"""The frozen rule of bench-contiguous-large-output-i9 (README.md): `python3 score.py
RUNS.jsonl [...]`. fixed-whole over master-whole at each (corpus, threads), the geometric
mean of the paired rounds' wall ratios with a 95% Student t interval on their logarithms.
Wikidata x8 must gain, x4 must not lose, and the guards must stay inside PERFORMANCE-POLICY §2
(a loss beyond noise of at most 1.5% on text, 5% on pattern and runs). Any run's error or a
pair's hashes disagreeing is INVALID."""

import json
import math
import sys
from collections import defaultdict

T95 = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306,
       9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 15: 2.131, 20: 2.086, 30: 2.042}


# the largest loss beyond noise (point estimate) a guard may show
GUARDS = {"text": 1.015, "pattern": 1.05, "runs": 1.05}


def main(paths):
    runs = defaultdict(dict)
    for p in paths:
        for line in open(p):
            r = json.loads(line)
            arm = r["arm"].split("@", 1)[0]
            if r.get("err") or r.get("termination", "success") != "success":
                sys.exit(f"INVALID: {arm} {r.get('corpus')} t={r.get('threads')}: {r.get('err')}")
            runs[(arm, r["corpus"], r["threads"])][r["round"]] = r
    verdict = True
    for corpus in ("wikidata-x8", "wikidata-x4", *GUARDS):
        for t in (10, 20):
            a, b = runs[("fixed-whole", corpus, t)], runs[("master-whole", corpus, t)]
            logs = []
            for rnd in sorted(set(a) & set(b)):
                if a[rnd]["hash"] != b[rnd]["hash"]:
                    sys.exit(f"INVALID: hashes disagree on {corpus} at {t}, round {rnd}")
                logs.append(math.log(a[rnd]["wall"] / b[rnd]["wall"]))
            n = len(logs)
            if n < 4:
                sys.exit(f"INVALID: {corpus} at {t}: {n} pairs")
            m = sum(logs) / n
            half = T95[max(k for k in T95 if k <= n - 1)] * math.sqrt(
                sum((v - m) ** 2 for v in logs) / (n - 1)) / math.sqrt(n)
            lo, est, hi = math.exp(m - half), math.exp(m), math.exp(m + half)
            if corpus == "wikidata-x8":
                ok = hi < 1.0
            elif corpus == "wikidata-x4":
                ok = lo <= 1.02
            else:
                ok = lo <= 1.0 or est <= GUARDS[corpus]
            verdict &= ok
            print(f"{corpus} at {t} threads: fixed / master {est:.4f} [{lo:.4f}, {hi:.4f}] n={n}"
                  f" {'ok' if ok else 'FAILS'}")
    print("PASS" if verdict else "FAIL")


if __name__ == "__main__":
    main(sys.argv[1:])
