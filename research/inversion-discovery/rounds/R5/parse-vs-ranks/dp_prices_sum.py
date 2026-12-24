"""summary of out/dp_prices.jsonl: exact all-parse frame-L lower bound per select price (x1, r-scaled)."""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
X1n, X1r = 209_697_662, 15_141_602
BYTES, SETTLE, CAP = X1n * 0.017 / 1e6, 14.50, 28.92
rows = [json.loads(l) for l in open(os.path.join(HERE, "out", "dp_prices.jsonl"))]
r8 = sum(d["r"] for d in rows)
print(f"{len(rows)} blocks {[d['id'] for d in rows]}, r {r8:,}; x1 scale by r {X1r / r8:.3f}; bytes {BYTES:.2f}, fused settle {SETTLE} (prices.md s0)")
print("| select price | lambda | exact LB (selects + copy body), ms x1 | + bytes | + settle (consistent 10 GB/s test) | vs cap 28.92 | copies / r |")
print("|---|---:|---:|---:|---:|---|---:|")
for k in ("L1", "L2", "RL", "L3"):
    ns = sum(d[k]["ns"] for d in rows)
    cp = sum(d[k]["copies"] for d in rows)
    lb = ns * X1r / r8 / 1e6
    tot = lb + BYTES + SETTLE
    print(f"| {k} {rows[0][k]['p']} | {rows[0][k]['lam']:.3f} | {lb:.2f} | {lb + BYTES:.2f} | {tot:.2f} | {'EXCLUDED' if tot > CAP else 'under'} (+{tot - CAP:.2f}) | {cp / r8:.4f} |")
