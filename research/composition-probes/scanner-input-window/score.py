#!/usr/bin/env python3
"""The frozen rule of bench-scanner-input-window-i9 (README.md): `python3 score.py RUNS.jsonl`.

window over copied at each (corpus, threads): the geometric mean of the paired rounds' ratios
of wall time and of peak RSS, with a 95% Student t interval on their logarithms. ADMIT needs a
Wikidata cell faster beyond noise at 8 or more threads, no Wikidata cell slower beyond noise,
no text cell slower beyond noise by more than 1.5%, no random cell more than 5% slower, and no
cell's peak RSS up by more than 10%. A missing cell, a failed run or a pair whose hashes
disagree is INVALID."""

import json
import math
import sys
from collections import defaultdict

T95 = {4: 2.776, 5: 2.571, 7: 2.365, 9: 2.262, 11: 2.201, 13: 2.160, 15: 2.131, 19: 2.093}
WIKIDATA = ("wikidata-x4", "wikidata")
CORPORA = WIKIDATA + ("text", "random")
THREADS = (4, 8, 10, 20)
ROUNDS = 16


def ratio(window, copied, field):
    logs = [math.log(window[r][field] / copied[r][field]) for r in sorted(window)]
    n = len(logs)
    mean = sum(logs) / n
    sd = math.sqrt(sum((v - mean) ** 2 for v in logs) / (n - 1))
    half = T95[max(k for k in T95 if k <= n - 1)] * sd / math.sqrt(n)
    return math.exp(mean - half), math.exp(mean), math.exp(mean + half)


def main(paths):
    runs = defaultdict(dict)
    for path in paths:
        for line in open(path):
            r = json.loads(line)
            arm = r["arm"].split("@", 1)[0]
            if r.get("err") or r.get("termination", "success") != "success":
                sys.exit(f"INVALID: {arm} {r.get('corpus')} t={r.get('threads')}: {r.get('err')}")
            runs[arm, r["corpus"], r["threads"]][r["round"]] = r
    gain, refused = False, []
    for corpus in CORPORA:
        for t in THREADS:
            where = f"{corpus} at {t} threads"
            a, b = runs["window", corpus, t], runs["copied", corpus, t]
            if set(a) != set(b) or len(a) != ROUNDS:
                sys.exit(f"INVALID: {where}: {len(a)} and {len(b)} runs, not {ROUNDS} pairs")
            if any(a[r]["hash"] != b[r]["hash"] for r in a):
                sys.exit(f"INVALID: hashes disagree on {where}")
            lo, est, hi = ratio(a, b, "wall")
            _, rss, _ = ratio(a, b, "rss_kb")
            if corpus in WIKIDATA:
                gain |= t >= 8 and hi < 1.0
                bad = lo > 1.0
            elif corpus == "text":
                bad = lo > 1.0 and est > 1.015
            else:
                bad = est > 1.05
            if bad:
                refused.append(f"{where}: wall {est:.4f}")
            if rss > 1.10:
                refused.append(f"{where}: peak RSS {rss:.4f}")
            word = "SLOWER" if lo > 1.0 else "faster" if hi < 1.0 else "level"
            print(f"{where}: window / copied {est:.4f} [{lo:.4f}, {hi:.4f}] {word}; RSS {rss:.4f}")
    for r in refused:
        print(f"refused by {r}")
    print("ADMIT" if gain and not refused else "STOP")


if __name__ == "__main__":
    main(sys.argv[1:])
