#!/usr/bin/env python3
"""Compare every cable variant against plain Open walking on the same (possibly corrupted) link map:
taken, follower map (segment -> end anchor) and each segment's visited-rank sequence must be identical.
Usage: python3 malformed_check.py DUMP.jsonl"""
import json
import sys

bad = tot = 0
summ = {}
for line in open(sys.argv[1]):
    r = json.loads(line)
    for k, v in r.items():
        if not isinstance(v, dict) or not k.startswith("lanes_"):
            continue
        tot += 1
        same = (v["taken"] == r["base_taken"], v["fol_hash"] == r["base_fol"], v["seq_hash"] == r["base_seq"])
        s = summ.setdefault(k, [0, 0, 0])
        s[0] += 1
        s[1] += v["events"]
        if not all(same):
            bad += 1
            print("MISMATCH", r["id"], k, same, v["taken"], r["base_taken"])
        s[2] += int(r["base_taken"] == r["m"])
print(f"{tot} variant-blocks compared, {bad} mismatches")
for k, s in sorted(summ.items()):
    print(f" {k:15s} blocks {s[0]}, copies executed {s[1]}, blocks whose walk covers all m (Open would accept) {s[2]}")
