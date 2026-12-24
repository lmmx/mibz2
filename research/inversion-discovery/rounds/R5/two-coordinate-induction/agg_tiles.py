"""aggregate tiles.py: pooled |S|, P_S, tiles, bound C + P_S, per stopping-set family"""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
M = sum(r["m"] for r in rows)
C = sum(r["C"] for r in rows)
print(f"blocks {[r['id'] for r in rows]}  m = {M:,}  C = cells_D + cells_I = {C:,} = {C / M:.4f} m")
print(f"{'stopping set S':30s} {'|S|/m':>7s} {'P_S/m':>7s} {'|S|/P_S':>8s} {'tiles/m':>8s} {'tiles+|S|':>10s} {'(C+P_S)/m':>10s} {'slack/m':>8s} {'ok':>4s} {'flat dict B/n':>13s}")
names = [c["S"] for c in rows[0]["fams"]]
N = sum(r["n"] for r in rows)
for j, nm in enumerate(names):
    cs = [r["fams"][j] for r in rows]
    S = sum(c["size"] for c in cs)
    P = sum(c["P_S"] for c in cs)
    t = sum(c["tiles"] for c in cs)
    sl = sum(c["slack"] for c in cs)
    ok = all(c["bound_ok"] for c in cs)
    wb = sum(c["words_bytes_flat"] for c in cs)
    print(f"{nm:30s} {S / M:7.4f} {P / M:7.4f} {S / P:8.3f} {t / M:8.4f} {(t + S) / M:10.4f} {(C + P) / M:10.4f} {sl / M:8.4f} {str(ok):>4s} {wb / N:13.3f}")
