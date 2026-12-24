#!/usr/bin/env python3
"""The frozen rule of bench-scanner-input-window-i9 (README.md):
`python3 score.py batch-0000.json batch-0001.json`, the files the cooperative runner archives.

window over copied at each (corpus, threads): the geometric mean of the paired rounds' ratios
of wall time and of peak RSS, with a 95% Student t interval on their logarithms. ADMIT needs a
Wikidata cell faster beyond noise at 8 or more threads, no Wikidata cell slower beyond noise,
no text cell slower beyond noise by more than 1.5%, no random cell more than 5% slower, and no
cell's peak RSS up by more than 10%. A missing, repeated or unregistered run, a failed run, a
time or RSS that is not a positive number, or a pair whose hashes disagree is INVALID. The
number of Wikidata cells faster beyond noise at 8 or more threads is printed: one marginal
cell is weak evidence, because any of them can supply the gain."""

import json
import math
import sys
from collections import defaultdict
from pathlib import Path

T95 = {4: 2.776, 5: 2.571, 7: 2.365, 9: 2.262, 11: 2.201, 13: 2.160, 15: 2.131, 19: 2.093}
WIKIDATA = ("wikidata-x4", "wikidata")
CORPORA = WIKIDATA + ("text", "random")
THREADS = (1, 2, 4, 8, 10, 12, 16, 20)
ROUNDS = 16
ARMS = ("window", "copied")
GAIN_CELLS = len(WIKIDATA) * sum(t >= 8 for t in THREADS)


def ratio(window, copied, field):
    logs = [math.log(window[r][field] / copied[r][field]) for r in sorted(window)]
    n = len(logs)
    mean = sum(logs) / n
    sd = math.sqrt(sum((v - mean) ** 2 for v in logs) / (n - 1))
    half = T95[max(k for k in T95 if k <= n - 1)] * sd / math.sqrt(n)
    return math.exp(mean - half), math.exp(mean), math.exp(mean + half)


def positive(v):
    return type(v) in (int, float) and math.isfinite(v) and v > 0


def read(paths):
    """{(arm, corpus, threads): {round: sample}} over the archived batches."""
    runs = defaultdict(dict)
    for path in paths:
        for r in json.loads(Path(path).read_text())["samples"]:
            arm, corpus = r["arm"].split("@", 1)[0], Path(r["file"]).stem
            t, rnd = r["threads"], r["round"]
            where = f"{arm} {corpus} t={t} round {rnd}"
            if r.get("err") or r.get("termination") != "success":
                sys.exit(f"INVALID: {where}: {r.get('err') or r.get('termination')}")
            if arm not in ARMS or corpus not in CORPORA or t not in THREADS:
                sys.exit(f"INVALID: {where}: not registered")
            if type(rnd) is not int or not 0 <= rnd < ROUNDS:
                sys.exit(f"INVALID: {where}: not a registered round")
            if rnd in runs[arm, corpus, t]:
                sys.exit(f"INVALID: {where}: repeated")
            if not r.get("hash") or not all(positive(r.get(k)) for k in ("wall", "rss_kb")):
                sys.exit(f"INVALID: {where}: wall, RSS or hash")
            runs[arm, corpus, t][rnd] = r
    return runs


def main(paths):
    runs = read(paths)
    gains, refused = 0, []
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
                gains += t >= 8 and hi < 1.0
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
    print(f"Wikidata cells faster beyond noise at 8 or more threads: {gains} of {GAIN_CELLS}")
    print("ADMIT" if gains and not refused else "STOP")


if __name__ == "__main__":
    main(sys.argv[1:])
