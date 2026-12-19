"""score.py RESULTS: PLAN.md's stage-1 decision from time-*.tsv and census.tsv (rounds 1..7)."""

import csv, statistics, sys, collections

d = sys.argv[1]
for corpus in ("wikidata", "text"):
    rows = [
        r
        for r in csv.DictReader(open(f"{d}/time-{corpus}.tsv"), delimiter="\t")
        if r["round"] != "0"
    ]
    med = {
        k: statistics.median(int(r[k]) for r in rows)
        for k in ("front_ns", "oracle_ns", "decode_ns")
    }
    a = med["front_ns"] / med["decode_ns"]
    b = (med["front_ns"] - med["oracle_ns"]) / med["decode_ns"]
    per = sorted((int(r["front_ns"]) - int(r["oracle_ns"])) / int(r["decode_ns"]) for r in rows)
    print(
        f"{corpus}: median front {med['front_ns'] / 1e6:.1f} ms, oracle {med['oracle_ns'] / 1e6:.1f} ms, "
        f"decode {med['decode_ns'] / 1e6:.1f} ms; bound A {a:.2%}, bound B {b:.2%} "
        f"(per-round B {per[0]:.2%}..{per[-1]:.2%})"
    )
    if corpus == "wikidata":
        print("  decision:", "STOP (bound B < 8.5%)" if b < 0.085 else "CONTINUE to stage 2")
agg = collections.defaultdict(collections.Counter)
for r in csv.DictReader(open(f"{d}/census.tsv"), delimiter="\t"):
    c = agg[(r["file"], r["route"])]
    c["blocks"] += 1
    for f in ("prefer", "syms", "runs", "lits", "r1_16", "r17_31", "r32_254", "r255", "n"):
        c[f] += int(r[f])
for (f, route), c in sorted(agg.items()):
    L = c["lits"] or 1
    print(
        f"{f} {route}: {c['blocks']} blocks, selector {c['prefer']}, n {c['n']}, literals {c['lits']} "
        f"({c['lits'] / c['n']:.4f}/row), ranks 1-16 {c['r1_16'] / L:.1%}, 17-31 {c['r17_31'] / L:.1%}, "
        f">=32 {(c['r32_254'] + c['r255']) / L:.2%}"
    )
