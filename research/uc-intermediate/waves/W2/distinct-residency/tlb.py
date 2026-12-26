"""Summarise the TLB replay (run.py with DR_FRAMES=virtual DR_TLB=1): dTLB (64 entries, 4-way) and STLB (1,536,
12-way) misses per retained row by stream, for the tags x1tlb and distincttlb (imm order).
Usage: python3 tlb.py > out/tlb-summary.txt
"""
import csv, json
from collections import defaultdict

print("TLB replay (4 KiB virtual pages; dTLB 64/4-way, STLB 1,536/12-way; imm order; 12 x1 TRAIN spread, 12 distinct DEV)")
res = {}
for tag in ("x1tlb", "distincttlb"):
    ev = {e["slot"]: e for e in map(json.loads, open(f"out/events-{tag}.jsonl"))}
    m = sum(e["m"] for e in ev.values()); turns = sum(e["turns"] for e in ev.values()); n = sum(e["n"] for e in ev.values())
    acc = defaultdict(lambda: [0, 0, 0])
    for r in csv.DictReader(open(f"out/replay-{tag}-imm.tsv"), delimiter="\t"):
        a = acc[r["stream"]]; a[0] += int(r["acc"]); a[1] += int(r["l1m"]); a[2] += int(r["l2m"])
    res[tag] = (acc, m, turns, n)
print(f"{'stream':10s} {'x1 dTLB-miss/row':>17s} {'x1 STLB-miss/row':>17s} {'dist dTLB-miss/row':>19s} {'dist STLB-miss/row':>19s}")
for s in sorted(res["x1tlb"][0]):
    out = []
    for tag in ("x1tlb", "distincttlb"):
        acc, m, turns, n = res[tag]; a = acc[s]; out += [a[1] / m, a[2] / m]
    print(f"{s:10s} {out[0]:17.4f} {out[1]:17.5f} {out[2]:19.4f} {out[3]:19.5f}")
for tag in ("x1tlb", "distincttlb"):
    acc, m, turns, n = res[tag]; c = acc["chase"]
    tot1 = sum(a[1] for a in acc.values()); tot2 = sum(a[2] for a in acc.values())
    print(f"{tag}: chase dTLB misses/turn {c[1] / turns:.3f}, /row {c[1] / m:.3f}; STLB misses/turn {c[2] / turns:.5f};"
          f" all streams dTLB misses per byte {tot1 / n:.4f}, STLB {tot2 / n:.6f}")
