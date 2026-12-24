"""Checker re-pricing of settle-algebra Construction W (x1 core ms, 233 Open blocks).

Counts: the candidate's 233-block totals (out/all233_totals.txt), which this check reproduced EXACTLY on 12 map
blocks (counts12.jsonl: kept, skip, partial, chunks, gaps, gap bytes, kk, tiles, frames all equal), except the
precompute dictionary: Open holds one LONG entry per band, 106,866 entries / 10,244,526 B
(docs/journal/2026-12-20-astra-codesign.md C.10; research/composition-probes/carried-facts/results/R1-kernel-default.txt
"[106866, 10244526, 1708133, 4704]"), cross-checked here on 12 blocks: 5,473 LONG bands / 511,957 B vs 3,259 / 337,760
content-distinct (x1.68 / x1.52, the 233-block ratio is x1.668 / x1.509), and equal to P8's Open-verified long-band
counts on blocks 47/120/194/305/359/367.
Prices: exactly the candidate's rows (map/prices.md): CLMUL 0.2961, OP 0.1898 (LABELLED PROXY), MISS 3.65,
L1B 0.017/B, MULMOD 3 CLMUL; bases pf 0.06916, settle_l1 0.095, floor 0.04482, direct 0.0781.
"""
N_OUT = 209_691_304
CLK = 1.0846
CLMUL, OP, MISS, L1B = 0.273 * CLK, 0.175 * CLK, 3.65, 0.017
MULMOD = 3 * CLMUL
BASES = dict(pf=0.24 * 60.43 * 1e6 / N_OUT, atlas=0.095, floor=14 / 64 / 4.881, direct=0.0173 + 0.0608)
BARS = dict(pf=8.05, atlas=8.05, floor=8.05, direct=10.58)

kept, kk = 1_703_799, 526_899
skip, skipreg, folded, partial = 9_455_841, 8_962_304, 3_649_958, 1_962_735
chunks, gaps, tiles, frames = 13_105_799, 1_176_966, 25_368, 12_026
words64 = chunks / 64
seams = 2 * kept - kk
dist_c, dbytes_c = 64_073, 6_788_630          # candidate: content-distinct kept words
dist_o, dbytes_o = 106_866, 10_244_526        # Open's LONG entries (C.10), the precompute a decoder must do


def candidate_items(basis, dist=dist_c, dbytes=dbytes_c):
    return [("term 2 clmul", kept, 2 * CLMUL), ("record 16 B", kept, 16 * L1B),
            ("flips", 2 * kept + 2 * (skip - skipreg), OP), ("skip-map words", words64, CLMUL + MISS),
            ("folded-chunk iteration+mask", folded, OP), ("seam tests", seams, OP),
            ("precompute bytes", dbytes, basis), ("precompute per entry", dist, MULMOD + MISS),
            ("tiles", tiles, 12 * CLMUL), ("frames", frames, MULMOD + MISS)]


def ms(items):
    return sum(c * p for _, c, p in items) / 1e6


print("basis  saved | cand added  cand net | M1 precompute  | M2lo masks | M2hi per-gap | net M1  net M1+M2lo  net M1+M2hi | bar  | allowance/kept  needed/kept (M1+M2lo)")
res = {}
for k, bas in BASES.items():
    saved = skip * 16 * bas / 1e6
    a_c = ms(candidate_items(bas))
    a_1 = ms(candidate_items(bas, dist_o, dbytes_o))
    m1 = a_1 - a_c
    # M2lo: partial-chunk masks need byte-level kept boundaries the chunk-granular skip map does not carry.
    # Cheapest construction found: each kept word stores its two edge offsets into a per-chunk edge table at
    # spelling (2 OP per kept visit) and each folded chunk does one more lookup/AND (1 OP); table reset ignored.
    m2lo = (2 * kept + folded) * OP / 1e6
    # M2hi: the candidate's own kernel-faithful verifier iterates GAPS (count.py CHUNKVERIFY loop per gap);
    # a per-gap variable-trip loop (1-17 chunks, 39% of gaps < 16 B) mispredicts its exit on ~half the gaps.
    m2hi = m2lo + 0.5 * gaps * MISS / 1e6
    n1 = saved - a_1
    n2 = n1 - m2lo
    n3 = n1 - m2hi
    allow = (saved - BARS[k]) * 1e6 / kept
    need = (a_1 + m2lo) * 1e6 / kept
    res[k] = (saved, a_c, saved - a_c, n1, n2, n3)
    print(f"{k:6s} {saved:6.2f} | {a_c:5.2f} {saved-a_c:7.2f} | {m1:+.2f} | {m2lo:+.2f} | {m2hi:+.2f} | {n1:6.2f} {n2:8.2f} {n3:8.2f} | {BARS[k]:5.2f} | {allow:5.2f} ns  {need:5.2f} ns")

# break-even settle price after M1 (+ M2lo): saved = skip*16*b ; added depends on b only via precompute bytes
for lab, extra in (("M1", 0.0), ("M1+M2lo", (2 * kept + folded) * OP / 1e6)):
    fixed = ms([it for it in candidate_items(0.0, dist_o, dbytes_o)]) + extra
    be = (BARS["pf"] + fixed) * 1e6 / (skip * 16 - dbytes_o)
    print(f"break-even fused-settle price after {lab}: {be:.4f} ns/B (candidate 0.0880; pf model 0.0692, settle_l1 0.095)")

# M3 (reject-only evidence, VM): C.10 'visit and mark' at real LONG exits, paired consumer ratios 1.157 (JCC32)
# / 1.253 (default) on 117 training blocks; optimistic projection = ratio x i9 pf spell_settle 60.43 ms.
for nm, r in (("JCC32", 1.157286), ("default", 1.252665)):
    print(f"M3 C.10 mark ratio {nm} {r:.3f} x pf spell_settle 60.43 = +{(r-1)*60.43:.2f} ms (candidate charges flips+record "
          f"{(ms([('f', 2*kept + 2*(skip-skipreg), OP), ('r', kept, 16*L1B)])):.2f} ms)")
# per kept visit: candidate's marker + record vs C.10 local ns per visit
print(f"marker+record charged per kept visit: {(2*kept + 2*(skip-skipreg))*OP/kept + 16*L1B:.2f} ns; C.10 measured 8.43-16.44 local ns per LONG visit")

# ---------------------------------------------------------------- LAM x g sweep with M1 (scaled) + M2lo
import json
rows = [json.loads(l) for l in open("/home/user/mibz2/research/inversion-discovery/rounds/R2/settle-algebra/out/all233.jsonl")]
ratio = {16: (106_866 / 64_073, 10_244_526 / 6_788_630)}       # exact 233-block (C.10) at LAM 16
for l in open("/home/user/mibz2/research/inversion-discovery/rounds/R2/checks/settle-algebra/lam_ratio.txt"):
    r = json.loads(l)
    ratio.setdefault(r["lam"], (r["r_entries"], r["r_bytes"]))   # 12-block ratios for LAM > 16 (labelled scaled)
print("\nLAM g | cand net pf / atlas | corrected (M1+M2lo) net pf / atlas / direct | bar pf 8.05, direct 10.58")
best = None
for lam in (16, 24, 32, 48, 64):
    k = f"lam{lam}"
    G = lambda x: sum(r[k][x] for r in rows)
    for g in (8, 16, 32):
        kept_, kk_ = G("kept"), G("kk_adjacent")
        chunks_, skip_, skipreg_ = G(f"chunks{g}"), G(f"skip{g}"), G(f"skipreg{g}")
        folded_ = chunks_ - skip_
        dist_, db_ = G("distinct"), G("distinct_bytes")
        re_, rb_ = ratio[lam]
        out = []
        for bas in (BASES["pf"], BASES["atlas"], BASES["direct"]):
            def added(dist, db):
                return (kept_ * 2 * CLMUL + kept_ * 16 * L1B + (2 * kept_ + 2 * (skip_ - skipreg_)) * OP
                        + chunks_ / 64 * (CLMUL + MISS) + folded_ * OP + (2 * kept_ - kk_) * OP
                        + db * bas + dist * (MULMOD + MISS) + tiles * 12 * CLMUL + frames * (MULMOD + MISS)) / 1e6
            saved = skip_ * g * bas / 1e6
            cand = saved - added(dist_, db_)
            corr = saved - added(dist_ * re_, db_ * rb_) - (2 * kept_ + folded_) * OP / 1e6
            out.append((cand, corr))
        print(f"{lam:3d} {g:2d} | {out[0][0]:5.2f} / {out[1][0]:5.2f} | {out[0][1]:5.2f} / {out[1][1]:5.2f} / {out[2][1]:5.2f}")
        if best is None or out[1][1] > best[0]:
            best = (out[1][1], lam, g, out[0][1])
print(f"best corrected atlas-basis net over the sweep: {best[0]:.2f} ms (LAM {best[1]}, g {best[2]}; pf {best[3]:.2f}) vs bar 8.05")
