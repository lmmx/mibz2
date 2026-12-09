"""Summarise census.jsonl (census.rs output) against MONODROMY's recorded per-block floors
(docs/journal/monodromy/2026-11-15-width-orders/wikidata.jsonl). Standard library only.
  python3 summarise.py census.jsonl RECORDED.jsonl"""
import collections, json, sys

rows = [json.loads(l) for l in open(sys.argv[1])]
rec = {r["block"]: r for r in map(json.loads, open(sys.argv[2]))}
assert len(rows) == len(rec) == 233
n = sum(r["n"] for r in rows); R = sum(r["runs"] for r in rows)
z0 = sum(r["z0"] for r in rows); F = sum(r["floor_lc"] for r in rows)
print(f"blocks {len(rows)}, rows {n:,}, runs {R:,}, r/n {R/n:.4f}")
same_n = all(r["n"] == rec[r["block"]]["n"] and r["runs"] == rec[r["block"]]["runs"] for r in rows)
lc_eq_rec = sum(r["floor_lc"] == rec[r["block"]]["floor"] for r in rows)
lc_eq_union = sum(r["floor_lc"] == r["floor_union"] for r in rows)
thm = sum(r["rk_direct"] == r["rk_theorem"] for r in rows)
print(f"n and r agree with the record on every block: {same_n}")
print(f"floor_lc = recorded geo floor: {lc_eq_rec}/233; = |T u B| from LF^-1: {lc_eq_union}/233; "
      f"r_k = 1 + sum min(k, l), k<=4: {thm}/233")
print(f"sum floor {F:,} = {F/R:.6f} r (recorded {sum(rec[b]['floor'] for b in rec)/R:.6f} r); "
      f"z0 {z0:,} = {z0/(R-233):.4f} of the r - 1 connections")
spec = collections.Counter()
for r in rows:
    for l, c in r["spectrum"]:
        spec[l] += c
C = sum(spec.values()); S = sum(l * c for l, c in spec.items())
assert C == R - 233 and S == n - 233
print(f"connections {C:,}, sum l {S:,}, mean {S/C:.3f} (= (n - 1)/(r - 1) pooled)")
def q(p):
    acc = 0
    for l in sorted(spec):
        acc += spec[l]
        if acc >= p * C: return l
print("quantiles of l: " + ", ".join(f"{p}: {q(p)}" for p in (0.5, 0.75, 0.9, 0.95, 0.99, 0.999)),
      f"max {max(spec)}")
print("spectrum #{l = k} (pooled), share of connections, share of gaps:")
for k in range(1, 13):
    print(f"  {k:>3} {spec[k]:>9,} {spec[k]/C:7.4f} {k*spec[k]/S:7.4f}")
bands = [(13, 16), (17, 32), (33, 64), (65, 128), (129, 256), (257, 1024), (1025, 4096), (4097, 10**9)]
for a, b in bands:
    c = sum(v for l, v in spec.items() if a <= l <= b); g = sum(l * v for l, v in spec.items() if a <= l <= b)
    print(f"  {a}-{b if b < 10**9 else 'max'}: {c:,} {c/C:.4f} {g/S:.4f}")
# E = n - r2 = sum (l - 2)+ ; concave r_k
E = sum(max(l - 2, 0) * c for l, c in spec.items())
r2 = sum(r["rk_direct"][1] for r in rows)
print(f"E = n - r2 = {n - r2:,} = sum (l-2)+ = {E:,}: {E == n - r2}")
print("pooled r_k / r, k = 1..4:", [round(sum(r['rk_direct'][k] for r in rows) / R, 4) for k in range(4)])
# per-block
per = sorted(r["floor_lc"] / r["runs"] for r in rows)
mz = sorted(r["z0"] / (r["runs"] - 1) for r in rows)
mean = sorted((r["n"] - 1) / (r["runs"] - 1) for r in rows)
print(f"per block floor/r: min {per[0]:.4f} median {per[116]:.4f} max {per[-1]:.4f}; "
      f"z0/(r-1): min {mz[0]:.4f} median {mz[116]:.4f} max {mz[-1]:.4f}; "
      f"(n-1)/(r-1): min {mean[0]:.2f} median {mean[116]:.2f} max {mean[-1]:.2f}")
long = sorted(rows, key=lambda r: -r["max_l"])[:3]
print("longest connections:", [(r["block"], r["max_l"], r["n"]) for r in long])
# mean over l >= 2 (the strict connections, r2 - r of them)
C2 = C - spec[1]; S2 = S - spec[1]
print(f"strict connections (l >= 2) {C2:,} = r2 - r: {C2 == r2 - R}; their mean length {S2/C2:.2f}")
