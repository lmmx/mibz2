"""Pooled and per-block summary of wikidata.jsonl (lanes.rs output). Standard library only."""
import json, sys, statistics as st

rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else "wikidata.jsonl")]
R = sum(d["r"] for d in rows)
FL = sum(d["floor"] for d in rows)
print(f"blocks {len(rows)}, runs {R:,}, floor r2-1 {FL:,} ({FL/R:.4f} per run)")
keys = [k for k in rows[0] if isinstance(rows[0][k], dict)]
print(f"{'arm':>5} {'L':>3} {'steps/r':>8} {'paid/r':>7} {'ticks/r':>8} {'ideal/r':>8} {'busy':>7} {'busy min':>8} {'init free/r':>11}")
for k in keys:
    pol = next(p for p in ("g1", "g2", "s", "rp") if k.startswith(p)); L = int(k[len(pol):])
    T = sum(d[k]["ticks"] for d in rows)
    if pol == "rp":
        S = sum(d["g11"]["steps"] for d in rows); P = sum(d["g11"]["paid"] for d in rows)
        per = [d["g11"]["steps"] / (L * d[k]["ticks"]) for d in rows]
        init = float("nan")
    else:
        S = sum(d[k]["steps"] for d in rows); P = sum(d[k]["paid"] for d in rows)
        per = [d[k]["steps"] / (L * d[k]["ticks"]) for d in rows]
        init = sum(d[k]["initial_free"] for d in rows) / R
        assert all(d[k]["left"] == 1 and d[k]["final_len"] == d["n"] for d in rows)
    print(f"{pol:>5} {L:>3} {S/R:8.4f} {P/R:7.4f} {T/R:8.4f} {FL/(L*R):8.4f} {S/(L*T):7.4f} {min(per):8.4f} {init:11.4f}")
