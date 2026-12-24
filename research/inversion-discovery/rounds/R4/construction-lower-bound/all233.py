#!/usr/bin/env python3
"""All-233 per-block ratio of Open's steps to the junction bound, from EXISTING per-block records only (no block
loads): R2 cut-orbit-bands all233.*.jsonl gives the R2-atom overlay d_2(R2) = strip_span_sum + root_overlaps per block
(R2 roots = I-gaps split at byte buckets, so d_2(R2) >= r2E = d_2(Open atoms)); block-costs.tsv gives Open's steps.
Cross-checks d_2(R2) against this round's own fresh8.jsonl (d_r2[0]) on the 8 fresh blocks.
Also checks the census x1 total r2E = 1,831,217 is consistent: sum d_2(R2) - r2E_census = bucket-spanning I-gaps."""
import csv
import glob
import json

import numpy as np

R2 = "/home/user/mibz2/research/inversion-discovery/rounds/R2/cut-orbit-bands/all233.?.jsonl"
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
HERE = "/home/user/mibz2/research/inversion-discovery/rounds/R4/construction-lower-bound/"

rec = {}
for f in sorted(glob.glob(R2)):
    for line in open(f):
        r = json.loads(line)
        rec[r["id"]] = r
cost = {int(r["block"]): r for r in csv.DictReader(open(COSTS), delimiter="\t") if r["is_open"] == "1"}
assert set(rec) == set(cost), (len(rec), len(cost))
ids = sorted(rec)
d2 = np.array([rec[i]["strip_span_sum"] + rec[i]["root_overlaps"] for i in ids], np.int64)
steps = np.array([int(cost[i]["steps"]) for i in ids], np.int64)
eq = np.array([int(cost[i]["equal"]) for i in ids], np.int64)
init = np.array([int(cost[i]["init_nodes"]) for i in ids], np.int64)
fin = np.array([int(cost[i]["final_nodes"]) for i in ids], np.int64)
bands = np.array([int(cost[i]["bands"]) for i in ids], np.int64)
strips = np.array([int(cost[i]["strips"]) for i in ids], np.int64)
pieces = np.array([rec[i]["pieces"] for i in ids], np.int64)
floors = np.array([rec[i]["floors"] for i in ids], np.int64)
p8 = np.array([rec[i]["band_word_bytes"] - rec[i]["bands"] for i in ids], np.int64)
print("blocks", len(ids))
print("x1 sums: d2(R2 atoms) %d  steps %d  eq %d  init %d  final %d  bands %d  strips %d" % (
    d2.sum(), steps.sum(), eq.sum(), init.sum(), fin.sum(), bands.sum(), strips.sum()))
print("census r2E x1 1,831,217 -> bucket-spanning I-gap splits implied: %d" % (d2.sum() - 1831217))
rat = steps / d2
q = np.percentile(rat, [0, 10, 50, 90, 100])
print("steps / d2(R2): pooled %.4f  min %.4f p10 %.4f med %.4f p90 %.4f max %.4f" % ((steps.sum() / d2.sum(),) + tuple(q)))
print("steps / r2E(census x1): pooled %.4f" % (steps.sum() / 1831217))
print("pieces/steps %.3f floors/steps %.3f p8/steps %.3f" % (pieces.sum() / steps.sum(), floors.sum() / steps.sum(), p8.sum() / steps.sum()))
print("d2/strips %.3f d2/(strips+bands) %.3f  bands/d2 %.3f" % (d2.sum() / strips.sum(), d2.sum() / (strips + bands).sum(), bands.sum() / d2.sum()))
# worst / best blocks
o = np.argsort(rat)
print("lowest ratio blocks", [(ids[j], round(float(rat[j]), 4)) for j in o[:5]])
print("highest ratio blocks", [(ids[j], round(float(rat[j]), 4)) for j in o[-5:]])
# cross-check with fresh8
try:
    for line in open(HERE + "fresh8.jsonl"):
        r = json.loads(line)
        i = r["id"]
        print("check", i, "d_r2[0] own", r["d_r2"][0], "R2 record", int(d2[ids.index(i)]),
              "match" if r["d_r2"][0] == int(d2[ids.index(i)]) else "MISMATCH",
              "| r2E own", r["r2E_formula"], "steps", r["open_steps"])
except FileNotFoundError:
    pass
