#!/usr/bin/env python3
"""Synthetic exactness report: per case, executed copies and RLE1 hazards with the clear off (0) and on (1).
Usage: python3 syn_report.py SYNDATA_DIR"""
import json
import sys

S = sys.argv[1]
names = {}
for rc in (0, 1):
    print(f"RLE1 clear {rc}: events / hazard events (count-byte placement differs between source and target words)")
    for line in open(f"{S}/syn_rc{rc}.jsonl"):
        r = json.loads(line)
        cells = []
        for k, v in r.items():
            if isinstance(v, dict):
                cells.append(f"{k} {v['events']}/{v['rle_hazard_ev']}")
        print(f"  block {r['id']} m {r['m']} twins {r['twins_lane']} edited {r['edited']}: " + "; ".join(cells))
