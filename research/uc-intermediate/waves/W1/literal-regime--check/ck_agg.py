"""Aggregate ck_counts.py JSON lines. Usage: python3 ck_agg.py FILE"""
import json
import sys

rows = []
for line in open(sys.argv[1]):
    line = line.strip()
    if line:
        rows.append(json.loads(line))
rows.sort(key=lambda r: r["id"])
S = {k: sum(r[k] for r in rows) for k in rows[0] if k != "id"}
m = S["m"]
print(f"blocks {len(rows)}  m {m:,}  literal {S['lit']:,} ({S['lit']/m:.4%})")
print(f"desc: cand {S['desc_cand']:,} ({S['desc_cand']/m:.4%})  J {S['desc_J']:,}  dead {S['desc_dead']:,} "
      f"({S['desc_dead']/m:.4%} of m, {S['desc_dead']/S['lit']:.4%} of literal)  J/dead {S['desc_J']/S['desc_dead']:.4f}  "
      f"dead/cand {S['desc_dead']/S['desc_cand']:.4f}  wasted {S['desc_wasted']}")
print(f"desc: touched {S['desc_touched']:,} ({S['desc_touched']/S['desc_cand']:.4f}/cand, {S['desc_touched']/m:.4%} of m)  "
      f"non-cand touched {S['desc_touched']-S['desc_cand']:,}  transitions {S['desc_trans']:,} ({S['desc_trans']/len(rows):.1f}/blk)  "
      f"bytes {S['desc_bytes']/len(rows):.1f}/blk")
print(f"desc: pairs {S['desc_pairs']:,} runs {S['desc_runs']:,} pairs==runs blocks "
      f"{sum(r['desc_pairs']==r['desc_runs'] for r in rows)}/{len(rows)} max pairs {max(r['desc_pairs'] for r in rows)}")
print(f"desc: dead w1 {S['desc_dead_w1']:,}  w>=2 {S['desc_dead']-S['desc_dead_w1']:,}; covered==m blocks "
      f"{sum(r['desc_cov']==r['m'] for r in rows)}/{len(rows)}; J==dead blocks {sum(r['desc_J']==r['desc_dead'] for r in rows)}")
d = sorted(r["desc_dead"] / r["m"] for r in rows)
print(f"desc dead/m per block: min {d[0]:.4f} p10 {d[len(d)//10]:.4f} median {d[len(d)//2]:.4f} max {d[-1]:.4f}")
print(f"parity: cand {S['par_cand']:,} ({S['par_cand']/m:.4%})  J {S['par_J']:,}  dead {S['par_dead']:,} ({S['par_dead']/m:.4%})  "
      f"J/dead {S['par_J']/S['par_dead']:.4f}  pairs {S['par_pairs']:,} max {max(r['par_pairs'] for r in rows)}  "
      f"covered==m {sum(r['par_cov']==r['m'] for r in rows)}/{len(rows)}")
d = sorted(r["par_dead"] / r["m"] for r in rows)
print(f"parity dead/m per block: min {d[0]:.4f} median {d[len(d)//2]:.4f} max {d[-1]:.4f}")
