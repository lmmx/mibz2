#!/usr/bin/env python3
"""stepstats.py: per-step census of the shipped elimination on the captures (elimsim replay).

Reports, per block and in total: step kinds, node classes of the two tails (strip / dgap / igap,
'+' once the node has been rewritten by a join), empty-word shares, kind run lengths (stickiness),
the share of steps whose next tail is the original-order neighbour (prev link never rewritten),
and the inline/cold join split.
    python3 stepstats.py
"""
import collections
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import elimsim  # noqa: E402
from load import blocks  # noqa: E402


def census(b):
    recs = []
    r = elimsim.run_block(b, recs.append)
    kind = r["kind"]
    touched = set()
    cls = collections.Counter()
    k_count = collections.Counter()
    empty = collections.Counter()
    runs = []
    last, run = None, 0
    cold = inline = 0
    for d in recs:
        k = d["k"]
        k_count[k] += 1
        cx = kind[d["x"]] + ("+" if d["x"] in touched else "")
        cy = kind[d["y"]] + ("+" if d["y"] in touched else "")
        cls[(k, cx, cy)] += 1
        empty[(d["lx"] == 0, d["ly"] == 0)] += 1
        if d["lx"] and d["ly"]:
            if d["lx"] <= 32 and d["ly"] <= 32:
                inline += 1
            else:
                cold += 1
        if k == "bw" or k == "eq":
            touched.add(d["x"])
        if k == "tw":
            touched.add(d["y"])
        if k == last:
            run += 1
        else:
            if last is not None:
                runs.append((last, run))
            last, run = k, 1
    runs.append((last, run))
    return r, recs, cls, k_count, empty, runs, inline, cold


def main():
    tot_cls = collections.Counter()
    tot_k = collections.Counter()
    tot_empty = collections.Counter()
    tot_runlen = collections.Counter()
    tot_inline = tot_cold = tot_steps = 0
    trans = collections.Counter()
    for b in blocks():
        r, recs, cls, k_count, empty, runs, inline, cold = census(b)
        tot_cls.update(cls)
        tot_k.update(k_count)
        tot_empty.update(empty)
        tot_inline += inline
        tot_cold += cold
        tot_steps += r["steps"]
        for k, ln in runs:
            tot_runlen[(k, min(ln, 8))] += ln
        for a, c in zip(recs, recs[1:]):
            trans[(a["k"], c["k"])] += 1
    S = tot_steps
    print(f"steps {S}")
    print("kinds", {k: f"{v / S:.3f}" for k, v in tot_k.items()})
    print("empty (wx==0, wy==0):", {k: f"{v / S:.3f}" for k, v in tot_empty.items()})
    print(f"joins inline {tot_inline} ({tot_inline / S:.3f}/step) cold {tot_cold} ({tot_cold / S:.4f}/step)")
    print("kind transitions P(next|prev):")
    for a in ("bw", "tw", "eq"):
        row = sum(v for (p, _q), v in trans.items() if p == a)
        print("  ", a, {q: f"{trans[(a, q)] / row:.3f}" for q in ("bw", "tw", "eq")})
    print("steps in kind runs of length L (L capped at 8):")
    for k in ("bw", "tw", "eq"):
        print("  ", k, {ln: f"{tot_runlen[(k, ln)] / S:.3f}" for ln in range(1, 9)})
    print("tail classes (kind, x class, y class) top 25:")
    for (k, cx, cy), v in tot_cls.most_common(25):
        print(f"   {k} x={cx:7s} y={cy:7s} {v / S:.4f}")


if __name__ == "__main__":
    main()
