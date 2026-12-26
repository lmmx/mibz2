#!/usr/bin/env python3
"""Aggregate cmo-check JSONL (one object per block) into totals: python3 agg_check.py DUMP.jsonl > TOT.json"""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1]) if l.strip()]
tot = {"blocks": len(rows), "ids": [r["id"] for r in rows]}
scal = ["n", "m", "twins_text", "twins_lane", "weq_pairs", "edited", "tw_edited", "base_rounds"]
for k in scal:
    tot[k] = sum(r[k] for r in rows)
tot["bits18_blocks"] = sum(1 for r in rows if r["m"] > 131072)
tot["bits18_m"] = sum(r["m"] for r in rows if r["m"] > 131072)
var = {}
for r in rows:
    for k, v in r.items():
        if not isinstance(v, dict):
            continue
        a = var.setdefault(k, {})
        for x, y in v.items():
            if isinstance(y, list):
                a[x] = [p + q for p, q in zip(a.get(x, [0] * len(y)), y)]
            else:
                a[x] = a.get(x, 0) + y
tot["var"] = var
# per-variant share of skip on bits-18 blocks
b18 = {}
for r in rows:
    if r["m"] > 131072:
        for k, v in r.items():
            if isinstance(v, dict):
                b18[k] = b18.get(k, 0) + v["skip"]
tot["bits18_skip"] = b18
json.dump(tot, sys.stdout, indent=0)
