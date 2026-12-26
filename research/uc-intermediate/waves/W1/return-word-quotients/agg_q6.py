"""Aggregate q6 (B3 counts) with the code-space check against q3's per-block base_codes and bits.
Code space per block: base_codes + 4096 (arithmetic pair region) + 96 (anchor literal aliases) <= stop,
stop = 32767 at bits 17, 16383 at bits 18 (65535 >> ... rule: min(u32::MAX >> bits, 65535))."""
import sys, json
R = {r["id"]: r for r in map(json.loads, open(sys.argv[1]))}
Q = {r["id"]: r for r in map(json.loads, open(sys.argv[2]))}
assert set(R) == set(Q), "id sets differ"
N = len(R); S = lambda k: sum(r[k] for r in R.values())
m = S("m")
print(f"blocks {N}  m {m:,}  lit {S('lit'):,} ({S('lit')/m:.4f})  tested (literal S64 u) {S('tested'):,} ({S('tested')/m:.4f})")
for o in ("fit", "nat", "rev"):
    p = S(f"patched_{o}"); jw = S(f"jw_{o}")
    assert jw == m - p, (o, jw, m - p)
    per = [r[f"patched_{o}"] / r["m"] for r in R.values()]
    print(f"{o}: cand {S(f'cand_{o}')/m:.4f} m  elig {S(f'elig_{o}')/m:.4f} m  patched = removed {p:,} = {p/m:.4f} m"
          f"  per-block [{min(per):.4f}, {max(per):.4f}]  pairs/blk mean {S(f'pairs_{o}')/N:.0f} max {max(r[f'pairs_{o}'] for r in R.values())}")
for f in (1.0, 2.0):   # base_codes counts maximal bands; x2 covers the shipped split (3,553 vs 2,568 bands) and RLE1 edits
    worst = 0; over = 0
    for i, q in Q.items():
        use = (f * q["base_codes"] + 4096 + 96) / q["stop"]
        worst = max(worst, use); over += use > 1
    print(f"code space {f:.0f}*base+4096+96 > stop: {over} blocks (max use {worst:.3f} of stop)")
