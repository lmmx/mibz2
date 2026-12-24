"""settle-algebra pricing (x1 core ms, 233 Open blocks).  Prices ONLY from map/prices.md (row cited):
  SETTLE_PF   fused RLE1+CRC settle, pf route model: 0.24 x spell_settle 60.43 ms (prices.md s0, s3, plan.py
              weights) = 14.503 ms over out_bytes 209,691,304  -> 0.06916 ns/B
  SETTLE_L1   settle_l1_byte (fused RLE1+CRC in L1 tiles) 10T 0.095 ns/B (i9p:5220 H)      [upper basis]
  SETTLE_FL   i9 floor 'settle-crc p5 14 cyc/64 B' (i9f, prices.md s3) at the 10T clock 4.881 GHz
              (release-prices first-touch row) = 0.04482 ns/B                              [floor basis]
  DIRECT      rle1 0.0173 + crc 0.0608 ns/B 10T separate passes (prices.md s3: 3.63 + 12.75 ms)
  CRC10       crc_unfused_byte 10T 0.0608 ns/B (i9p:5234 H)
  CLMUL       pxor_clmul 0.273 ns/word (catalogue s5, i9 1T) x 1.0846 10T clock factor (i9p:5244) = 0.2961
  OP          cmp8_ssse3 0.175 ns/run (catalogue s5) x 1.0846 = 0.1898   [proxy for one branch-free
              compare/flip/mask op; LABELLED PROXY]
  MISS        branch_miss 10T 3.65 ns (i9p:5146 H)
  L1B         word_copy_chunk32_byte 10T 0.017 ns/B (i9p:4989 M) [L1 record write/read per byte]
  RANK        rank512 5.07 ns/query (catalogue s5) x 1.0846 = 5.499
  MULMOD      one 32x32 multiply + Barrett reduction = 3 CLMUL
Bars (prices.md s2): pf 8.05, direct 10.58; 10 GB/s from pf needs 69.74 ms net (s0).
"""
import json
import sys

D = "/home/user/mibz2/research/inversion-discovery/rounds/R2/settle-algebra/out/"
N_OUT = 209_691_304
SETTLE_PF = 0.24 * 60.43 * 1e6 / N_OUT
SETTLE_L1 = 0.095
SETTLE_FL = 14 / 64 / 4.881
DIRECT = 0.0173 + 0.0608
CRC10 = 0.0608
CLK = 1.0846
CLMUL = 0.273 * CLK
OP = 0.175 * CLK
MISS = 3.65
L1B = 0.017
RANK = 5.07 * CLK
MULMOD = 3 * CLMUL
BAR_PF, BAR_DI, NEED10 = 8.05, 10.58, 69.74

rows = [json.loads(l) for l in open(D + "all233.jsonl")]
T = lambda k: sum(r[k] for r in rows)
tiles, frames = T("tiles"), T("frames")
print(f"price bases (ns/B): settle pf-model {SETTLE_PF:.5f}  settle_l1 10T {SETTLE_L1}  floor {SETTLE_FL:.5f}  direct {DIRECT:.4f}")
print(f"unit prices (ns): CLMUL {CLMUL:.4f}  OP {OP:.4f}  MISS {MISS}  L1B {L1B}/B  RANK {RANK:.3f}  MULMOD {MULMOD:.4f}\n")


def word_level(lam, g=16, basis=SETTLE_PF, ideal=False, verbose=False):
    k = f"lam{lam}"
    G = lambda x: sum(r[k][x] for r in rows)
    kept, kk, distinct, dbytes = G("kept"), G("kk_adjacent"), G("distinct"), G("distinct_bytes")
    chunks, skip, skipreg, partial = G(f"chunks{g}"), G(f"skip{g}"), G(f"skipreg{g}"), G(f"partial{g}")
    folded = chunks - skip
    words64 = chunks / 64
    seams = 2 * kept - kk
    items = []
    if ideal:   # irreducible core: 1 clmul/term (single-level power), 1 op/seam, 1 miss per bitmap word, precompute bytes
        items += [("term: 1 clmul", kept, CLMUL), ("seam RLE1 test", seams, OP), ("skip-map scan: 1 miss / 64 chunks", words64, MISS),
                  ("precompute bytes (fused settle basis)", dbytes, basis)]
    else:
        items += [("term: 2 clmul (two-level x^-8e)", kept, 2 * CLMUL),
                  ("record (e, C) write+read 16 B", kept, 16 * L1B),
                  ("skip-map flips (2/kept + 2/mid-chunk seam fix)", 2 * kept + 2 * (skip - skipreg), OP),
                  ("skip-map words: prefix-XOR clmul + loop-exit miss", words64, CLMUL + MISS),
                  ("folded-chunk iteration + mask", folded, OP),
                  ("seam RLE1 tests", seams, OP),
                  ("precompute: distinct-word bytes", dbytes, basis),
                  ("precompute: per word reduction + miss", distinct, MULMOD + MISS),
                  ("tile: reduce, x^(8L), Horner (12 clmul)", tiles, 12 * CLMUL),
                  ("frame: sub-tile Horner + miss", frames, MULMOD + MISS)]
    add = sum(c * p for _, c, p in items) / 1e6
    saved = skip * g * basis / 1e6
    if verbose:
        for nm, c, p in items:
            print(f"    {nm:52s} {c:>14,.0f} x {p:7.4f} ns = {c*p/1e6:7.3f} ms  ({c*p/kept:5.2f} ns per kept visit)")
    return dict(kept=kept, skip_bytes=skip * g, saved=saved, added=add, net=saved - add, per_kept_add=add * 1e6 / kept,
                breakeven_basis_pf=(BAR_PF + add) * 1e6 / (skip * g))


print("== Word-level settle on Open's tour (LAM 16, 16-B aligned chunks), itemised (pf-model basis for precompute)")
r = word_level(16, verbose=True)
print(f"  saved = skippable {r['skip_bytes']:,} B x {SETTLE_PF:.5f} = {r['saved']:.3f} ms; added {r['added']:.3f} ms "
      f"({r['per_kept_add']:.2f} ns/kept visit); NET {r['net']:.3f} ms vs bar {BAR_PF}; break-even settle price {r['breakeven_basis_pf']:.4f} ns/B\n")

print("== Sweep: LAM x granularity x price basis (net ms; pf bar 8.05, direct bar 10.58)")
print("LAM g | skippable %N | added ms (ns/kept) | net pf-model | net settle_l1 | net floor | net direct | idealised-core net pf-model | break-even ns/B (pf bar)")
for lam in (16, 24, 32, 48, 64):
    for g in (8, 16, 32):
        a = word_level(lam, g, SETTLE_PF)
        b = word_level(lam, g, SETTLE_L1)
        c = word_level(lam, g, SETTLE_FL)
        d = word_level(lam, g, DIRECT)
        e = word_level(lam, g, SETTLE_PF, ideal=True)
        print(f"{lam:3d} {g:2d} | {a['skip_bytes']/N_OUT:.4f} | {a['added']:.2f} ({a['per_kept_add']:.2f}) | {a['net']:6.2f} | {b['net']:6.2f} | {c['net']:6.2f} | {d['net']:6.2f} | {e['net']:6.2f} | {a['breakeven_basis_pf']:.4f}")

# ceilings
long_b = T("long_bytes")
print(f"\nceilings: all long-visit bytes free: pf-model {long_b*SETTLE_PF/1e6:.2f} ms, settle_l1 {long_b*SETTLE_L1/1e6:.2f}, direct {long_b*DIRECT/1e6:.2f};"
      f" whole settle pf-model {N_OUT*SETTLE_PF/1e6:.2f}, CRC floor (1T 0.0481) {N_OUT*0.0481/1e6:.2f}")

# ---------------------------------------------------------------- copy decoder variant
crow = [json.loads(l) for l in open(D + "copy233.jsonl")]
z = sum(r["z"] for r in crow)
print("\n== Copy decoder: CRC of copied segments from prefix CRCs (LZ77 oracle parse, 233 blocks)")
print("   law: R'(j) := sum of terms before j, normalised by x^(-8j) (prefix XOR); copy t <- s, d = t - s, length l:")
print("        term = (R'(s+l) xor R'(s)) * x^(-8d);  R'(j) = R'(a) xor C_raw(out[a..j)) * x^(-8j) for ANY stored a < j (or from above)")
print("   HONEST: R' stored only at the algebraic copies' own boundaries; endpoint = 1 rank (nearest stored boundary) + partial fold")
print("           (MULMOD + MISS setup + bytes at CRC10); per copy + 1 rank (quartet range: inertness), 1 term MULMOD, 2 R' stores,")
print("           finalize of the preceding folded region (2 MULMOD); saved = copied bytes x settle pf-model basis.")
print("   COND-BEST (conditional allowances: R' free at EVERY phrase boundary, location and inertness free): K0 partials,")
print("           per copy 2 partial setups + 1 term MULMOD only.")
print("LAM | copies | bytes %n | saved (settle pf-model) | honest partial B | honest cost | honest NET | cond-best partial B | cond-best cost | cond-best NET")
for lam in (8, 16, 32, 64, 128, 256, 1024):
    k = f"lam{lam}"
    c = sum(r[k]["copies"] for r in crow)
    by = sum(r[k]["bytes"] for r in crow)
    p_self = sum(r[k]["Kself"]["partial_bytes"] for r in crow)
    p_k0 = sum(r[k]["K0"]["partial_bytes"] for r in crow)
    saved = by * SETTLE_PF / 1e6
    fixed_h = 2 * (RANK + MULMOD + MISS) + RANK + MULMOD + 16 * L1B + 2 * MULMOD
    cost_h = (c * fixed_h + p_self * CRC10) / 1e6
    fixed_c = 2 * (MULMOD + MISS) + MULMOD
    cost_c = (c * fixed_c + p_k0 * CRC10) / 1e6
    print(f"{lam} | {c:,} | {by/209_697_662:.4f} | {saved:.2f} | {p_self:,} | {cost_h:.2f} | {saved-cost_h:6.2f} | {p_k0:,} | {cost_c:.2f} | {saved-cost_c:6.2f}")
print(f"   (charging R' at every phrase boundary instead of free: z = {z:,} x (2 MULMOD + 8 B store) = {z*(2*MULMOD+8*L1B)/1e6:.2f} ms)")
