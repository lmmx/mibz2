#!/usr/bin/env python3
"""Aggregate twin_check.py output and compare with the Rust oracle (tor-census cf variant 2)."""
import json
import sys

tw = [json.loads(l) for l in open(sys.argv[1])]
ru = {d["id"]: d for d in (json.loads(l) for l in open(sys.argv[2]))}
m = sum(d["m"] for d in tw)
print(f"blocks {len(tw)}  m {m:,}  twins {sum(d['twins'] for d in tw):,} = {sum(d['twins'] for d in tw) / m:.4f} m")
for key in ("nearest", "best", "best_strict"):
    sk = [sum(d[key]["skip"][t] for d in tw) for t in range(4)]
    cp = [sum(d[key]["copies"][t] for d in tw) for t in range(4)]
    bad = sum(sum(d[key]["bad"]) for d in tw)
    print(f"{key:12s} skip/m " + " ".join(f"{x / m:.4f}" for x in sk) + "  copies " + " ".join(f"{x:,}" for x in cp)
          + "  visits/copy " + " ".join(f"{a / b:.2f}" for a, b in zip(sk, cp)) + f"  bad words {bad}")
rs = [sum(ru[d["id"]]["cf"]["skip"][2][t] for d in tw) for t in range(4)]
rc = [sum(ru[d["id"]]["cf"]["copies"][2][t] for d in tw) for t in range(4)]
print("rust v2     skip/m " + " ".join(f"{x / m:.4f}" for x in rs) + "  copies " + " ".join(f"{x:,}" for x in rc))
print("nearest / rust v2 skip ratio " + " ".join(f"{sum(d['nearest']['skip'][t] for d in tw) / rs[t]:.4f}" for t in range(4)))
