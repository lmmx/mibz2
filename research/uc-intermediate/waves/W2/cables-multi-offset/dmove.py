#!/usr/bin/env python3
"""Offset movement at successful probes on the text-order MO oracle (c_text_mo dmove counters).
dmove = [|d'| > |d|, |d'| == |d|, |d'| < |d|, |d'| > 15]. Usage: python3 dmove.py out/train_dmove.jsonl[.gz]"""
import gzip
import json
import sys
from pathlib import Path

p = sys.argv[1]
raw = gzip.decompress(Path(p).read_bytes()) if p.endswith(".gz") else Path(p).read_bytes()
rows = [json.loads(x) for x in raw.decode().splitlines() if x.strip()]
assert all(r["id"] < 117 for r in rows)
M = sum(r["m"] for r in rows)
for ti, th in enumerate([1, 2, 4, 8, 16, 32]):
    mv = [sum(r["c_text_mo"][ti]["dmove"][q] for r in rows) for q in range(4)]
    so = sum(r["c_text_so"][ti]["skip"] for r in rows)
    mo = sum(r["c_text_mo"][ti]["skip"] for r in rows)
    pk = sum(r["c_text_mo"][ti]["probes_ok"] for r in rows)
    tot = sum(mv[:3])
    assert tot == pk
    print(f"theta {th:>2}: probes {pk:>9,}  grow {mv[0]:>9,} ({mv[0] / tot:.5f})  equal {mv[1]:>3}  shrink {mv[2]:>3}  "
          f"leave window {mv[3]:>9,} ({mv[3] / tot:.4f})  extra skip per probe {(mo - so) / pk:.3f}  "
          f"skip/m SO {so / M:.4f} MO {mo / M:.4f}  blocks {len(rows)}")
