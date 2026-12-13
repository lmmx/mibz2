"""Summarise data/sweeps-wikidata.jsonl against the frozen decision rule (README.md).

  python3 summarise.py data/sweeps-wikidata.jsonl > data/summary.txt
"""
import json
import os
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
MONO = os.path.join(HERE, "../../../docs/journal/monodromy")

rows = [json.loads(l) for l in open(sys.argv[1])]
rows.sort(key=lambda d: d["block"])
ctree = {d["block"]: d for d in map(json.loads, open(os.path.join(MONO, "2026-11-15-closure-structure/ctree_wikidata_all_closure.jsonl")))}
sched = {d["block"]: d for d in map(json.loads, open(os.path.join(MONO, "2026-11-15-width-orders/closure_wikidata.jsonl")))}

assert len(rows) == 233, len(rows)
mism = [d["block"] for d in rows if d["F"] != ctree[d["block"]]["free_steps"] or d["r"] != ctree[d["block"]]["runs"]]
print(f"blocks: {len(rows)}; F and r equal MONODROMY's free_steps and runs on {len(rows) - len(mism)} (mismatches: {mism})")
n = sum(d["n"] for d in rows)
r = sum(d["r"] for d in rows)
F = sum(d["F"] for d in rows)
S = sum(sched[d["block"]]["reducing_then_largest_cell"][0] for d in rows)
print(f"rows {n:,}; runs {r:,}; initial free closure F {F:,} ({F / r:.4f} per run)")
print(f"recorded largest-cell schedule S_rec {S:,} ({S / r:.4f} per run); F / S_rec = {F / S:.4f}")
print(f"worklist (G) corner tests {sum(d['G_tests'] for d in rows):,} ({sum(d['G_tests'] for d in rows) / F:.3f} per move)")


def q(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(p * len(xs)))]


verdicts = {}
for arm in ("RL", "LR"):
    print(f"\n== {arm} sweeps ==")
    sw = [d[arm]["sweeps"] for d in rows]
    print(f"sweeps to closure: median {statistics.median(sw)}, min {min(sw)}, p90 {q(sw, 0.9)}, max {max(sw)}")
    for key in ("to50", "to90", "to99"):
        xs = [d[arm][key] for d in rows]
        print(f"sweeps to {key[2:]}% of F: median {statistics.median(xs)}, max {max(xs)}; distribution {sorted(set(xs))}")
    width = max(len(d[arm]["moves"]) for d in rows)
    pooled = [sum(d[arm]["moves"][k] for d in rows if k < len(d[arm]["moves"])) for k in range(width)]
    acc = 0
    print("pooled moves by sweep (cumulative share of F):")
    for k, m in enumerate(pooled[:8]):
        acc += m
        print(f"  sweep {k + 1}: {m:,} ({acc / F:.4%})")
    first = [d[arm]["moves"][0] / d["F"] for d in rows]
    print(f"first-sweep share of F per block: min {min(first):.4f}, median {statistics.median(first):.4f}")
    tests = sum(d[arm]["tests"] for d in rows)
    print(f"corner tests {tests:,} ({tests / F:.3f} per move, {tests / r:.3f} per run)")
    med99 = statistics.median(d[arm]["to99"] for d in rows)
    med90 = statistics.median(d[arm]["to90"] for d in rows)
    if F / S >= 0.5 and med99 <= 16:
        v = "SWEEPABLE"
    elif med90 > 64:
        v = "DEPTH-BOUND"
    else:
        v = "PARTIAL"
    verdicts[arm] = v
    print(f"rule: F/S_rec {F / S:.4f} (>= 0.5), median to99 {med99} (<= 16), median to90 {med90} (> 64 is DEPTH-BOUND): {v}")

print(f"\nVERDICT (RL, the task's definition): {verdicts['RL']}  [LR control: {verdicts['LR']}]")
