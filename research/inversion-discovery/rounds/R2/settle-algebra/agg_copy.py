"""aggregate copy_crc.py output: per LAM, copied bytes, partial-fold bytes at phrase-boundary-only (K0)
and with free K-aligned checkpoints, endpoint shares."""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
n = sum(r["n"] for r in rows)
z = sum(r["z"] for r in rows)
print(f"blocks {len(rows)}  n {n:,}  z {z:,}  n/z {n/z:.2f}  copies {sum(r['copies'] for r in rows):,}")
lams = sorted(int(k[3:]) for k in rows[0] if k.startswith("lam"))
Ks = sorted(int(k[1:]) for k in rows[0]["lam2"] if k.startswith("K") and k[1:].isdigit()) + ["self"]
print("LAM | copies | bytes (% n) | overlap excl | " + " | ".join(f"K{K}: partial B (% of copied) / endpoints at stored boundary" for K in Ks))
for lam in lams:
    g = lambda k: sum(r[f"lam{lam}"][k] for r in rows)
    c, by = g("copies"), g("bytes")
    cells = []
    for K in Ks:
        pb = sum(r[f"lam{lam}"][f"K{K}"]["partial_bytes"] for r in rows)
        eb = sum(r[f"lam{lam}"][f"K{K}"]["endpoints_at_boundary"] for r in rows)
        cells.append(f"{pb:,} ({pb/max(1,by):.4f}) / {eb/max(1,2*c):.3f}")
    print(f"{lam} | {c:,} | {by:,} ({by/n:.4f}) | {g('overlap_excluded'):,} | " + " | ".join(cells))
