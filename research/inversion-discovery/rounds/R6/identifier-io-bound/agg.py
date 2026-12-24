"""R6 identifier-io-bound: aggregate the 8-block measurements, the AV / ideal-cache bound on all 233 blocks
(per-block identifier counts from map/census-tour/out/all233.jsonl), the price ladder and the cap comparison.

Usage: python3 agg.py idrand.jsonl,idrand_mid.jsonl idcache.jsonl,idcache_mid.jsonl > agg.out
Arithmetic only (< 1 s). x1 extrapolation: three corpus strata by identifier visits per block
(<= 60K: 194 blocks, 71.7% of I; 60-100K: 33 blocks, 22.4%; > 100K: 6 blocks, 5.9%), NI-weighted inside a stratum.
"""
from __future__ import annotations

import json
import math
import sys

import numpy as np

RAND = [json.loads(l) for f in sys.argv[1].split(",") for l in open(f)]
CACHE = [json.loads(l) for f in sys.argv[2].split(",") for l in open(f)]
assert [r["id"] for r in RAND] == [c["id"] for c in CACHE]
ALL = [json.loads(l) for l in open("/home/user/mibz2/research/inversion-discovery/map/census-tour/out/all233.jsonl")]

NI_X1 = 11_467_407  # census-tour 2.2 / identifier-core C1
OTHER_VISITS = 26_567_581 - NI_X1  # prices.md s1 m
D1 = 13.85  # R1 visit-lower-bound D1 (pf), RANKING-2 K6
CAP_LINKS, CAP_TQB = 28.92, 37.91  # prices.md s2
# prices (map/prices.md s4/s5; ns per unit, 10T unless noted)
P = dict(
    L1=0.67, L2=1.33, L3=4.45,  # rand_hop_mlp_open_l1/l2/l3 i9p:4954/4961/4968 (1T 0.60/1.15/4.05)
    L1_1T=0.60, L2_1T=1.15, L3_1T=4.05,
    chase_k4=0.450,  # catalogue s5 (1T, L1-hot 4-lane chase)
    seq_l1l2_B=0.006,  # seq_read_l1l2_byte i9p:4874 (1T 0.005)
    radix4=2.9, radix4_1T=2.1,  # radix_pass_4b i9p:5111 per item per 8-11 bit pass
    wire_floor=0.2151,  # wiring 10T floor (prices.md s3, i9f)
    wire_row=0.214,  # wire_row i9p:5075
    sel64=0.745, pext=0.443, rank512=5.07, wavelet=5.43,  # catalogue s5 (1T)
)


def wmean(vals, w):
    vals, w = np.asarray(vals, float), np.asarray(w, float)
    return float((vals * w).sum() / w.sum())


print("# R6 identifier-io-bound: aggregate\n")
ids = [r["id"] for r in RAND]
NIb = np.array([r["NI"] for r in RAND])
print("blocks:", ids, " fit: 26 85 145 56 162 53; held-out: 237 291 342 270 268 388")
print("NI per block:", NIb.tolist(), " sum", int(NIb.sum()), f" = {NIb.sum() / NI_X1:.2%} of x1 I")
print("W (#streaks >= 32) per block:", [r["W"] for r in RAND])

# ---- stratification for x1 extrapolation (corpus shares from census-tour all233 per-block counts)
allNI = np.array([r["literal_in_streak_ge"]["32"] for r in ALL])
EDGES = ((0, 60000), (60000, 100000), (100000, 10**9))
SH = [allNI[(allNI > lo) & (allNI <= hi)].sum() / allNI.sum() for lo, hi in EDGES]
STR = [[k for k, r in enumerate(RAND) if lo < r["NI"] <= hi] for lo, hi in EDGES]
print(f"\ncorpus (233): NI sum {allNI.sum():,}; strata shares of I {[round(x, 3) for x in SH]}")
print("sample strata:", [[ids[k] for k in st] for st in STR])
typ = STR[0]


def strat(get):
    """x1 estimate of a per-probe fraction: NI-weighted within strata, strata weighted by corpus share.
    returns (x1, typical stratum, heavier strata combined)"""
    per = [wmean([get(RAND[k], CACHE[k]) for k in st], NIb[st]) for st in STR]
    x1 = sum(w * v for w, v in zip(SH, per))
    hv = (SH[1] * per[1] + SH[2] * per[2]) / (SH[1] + SH[2])
    return x1, per[0], hv


# ---- M1: randomness
print("\n## M1. Same-unit fractions of identifier steps x_t -> x_{t+1} (NI-weighted over the 12 blocks), obs / null")
TABLES = ["row@1B", "R@4B", "K@3B", "I@2B", "I@0.5B"]
UNITS = ["line64", "page4k", "l1_32k", "l2_256k"]
for key, lab in (("same_unit", "all steps"), ("same_unit_uniq8", "unique-source steps")):
    print(f"\n{lab}:")
    print("| table | " + " | ".join(UNITS) + " |")
    print("|---|" + "---:|" * len(UNITS))
    for t in TABLES:
        cells = []
        for u in UNITS:
            o = wmean([r[key][t][u]["obs"] for r in RAND], NIb)
            nl = wmean([r[key][t][u]["null"] for r in RAND], NIb)
            cells.append(f"{o:.4f} / {nl:.4f}")
        print(f"| {t} | " + " | ".join(cells) + " |")
print("\nfootprint of the identifier probes (lines touched x 64 B), per block KiB:")
for t in ["row@1B", "R@4B", "K@4B", "K@3B", "I@4B", "I@2B", "I@0.5B"]:
    kb = [r["footprint"][t]["bytes"] / 1024 for r in RAND]
    print(f"  {t:7s} " + " ".join(f"{x:6.1f}" for x in kb) + f"   (>32K: {sum(x > 32 for x in kb)}/{len(kb)}, >256K: {sum(x > 256 for x in kb)}/{len(kb)})")
print("\nstep structure (I coordinates):")
for r in RAND:
    mi = r["mi_I"]
    print(f"  {r['id']:3d}: log2|d| obs {r['log2dist_I']['obs_mean']:.2f} null {r['log2dist_I']['null_mean']:.2f} (log2 NI {r['log2dist_I']['log2_NI']:.2f});"
          f" MI bits 16/64/1024 bins: {mi['16']['MI']:.2f}/{mi['64']['MI']:.2f}/{mi['1024']['MI'] - mi['1024']['MI_null']:.2f} (excess over null)"
          f" of H {mi['16']['H_tgt']:.2f}/{mi['64']['H_tgt']:.2f}/{mi['1024']['H_tgt']:.2f}; monotone {r['monotone_frac']:.3f};"
          f" bucket gap src/tgt med {r['bucket_gap_I']['src_med']:.0f}/{r['bucket_gap_I']['tgt_med']:.0f}")
print("\nrepeats and copies (share of identifier bytes):")
for r in RAND:
    print(f"  {r['id']:3d}: unique8 {r['uniq_share']['8']:.3f} (unique4 {r['uniq_share']['4']:.3f}, unique32 {r['uniq_share']['32']:.3f});"
          f" in LZ77 phrase >=8 {r['lz77']['id_bytes_in_phrase_ge']['8']:.3f}, >=4 {r['lz77']['id_bytes_in_phrase_ge']['4']:.3f};"
          f" hex share {r['hex_share_of_I_bytes']:.3f}; I rows in K {r['I_rows_in_K']:.3f}")
u8, _, _ = strat(lambda r, c: r["uniq_share"]["8"])
lz8, _, _ = strat(lambda r, c: r["lz77"]["id_bytes_in_phrase_ge"]["8"])
print(f"x1 estimate: unique8 share {u8:.3f} -> {u8 * NI_X1:,.0f} bytes; LZ77 >= 8 coverage {lz8:.3f}")

# ---- M2: misses under orders
print("\n## M2. L1 (512 lines) / L2 (4096 lines) miss fraction per probe, dedicated cache (x1-stratified)")
ORD = ["tour", "lanes12", "lockstep", "lockstep_unsorted", "sorted", "random"]
CT = ["R@4B", "K@3B", "I@2B", "I@0.5B"]
fr = {}
for t in CT:
    print(f"\n{t}: F lines per block", [c["res"][t]["F_lines"] for c in CACHE])
    print("| order | LRU L1 | OPT L1 | LRU L1 unique | OPT L1 unique | LRU L2 | OPT L2 | LRU L1 / L2 typical stratum | heavier strata |")
    print("|---|---:|---:|---:|---:|---:|---:|---|---|")
    for o in ORD:
        vals = {}
        for k in ("lru512", "opt512", "lru512_uniq", "opt512_uniq", "lru4096", "opt4096"):
            vals[k], vals[k + "_t"], vals[k + "_h"] = strat(lambda r, c, k=k: c["res"][t][o][k])
        fr[(t, o)] = vals
        print(f"| {o} | " + " | ".join(f"{vals[k]:.3f}" for k in ("lru512", "opt512", "lru512_uniq", "opt512_uniq", "lru4096", "opt4096"))
              + f" | {vals['lru512_t']:.3f} / {vals['lru4096_t']:.3f} | {vals['lru512_h']:.3f} / {vals['lru4096_h']:.3f} |")

# compulsory share (F/N) per table, x1-stratified
comp = {t: strat(lambda r, c, t=t: c["res"][t]["F_lines"] / c["NI"])[0] for t in CT}
print("\ncompulsory F/N per probe:", {t: round(v, 4) for t, v in comp.items()})

# ---- deferral lemma bound: misses >= N (1 - (C + W - 1)/F)
print("\n## Deferral lemma (any legal order, frontier W, cache C, random targets): misses/probe >= 1 - (C + W - 1)/F")
for t in CT:
    rows = []
    for c in CACHE:
        F = c["res"][t]["F_lines"]
        for W, lab in ((12, "W=12"), (c["W"], "W=streaks")):
            rows.append((c["id"], lab, max(0.0, 1 - (512 + W - 1) / F)))
    s12 = [x[2] for x in rows if x[1] == "W=12"]
    sW = [x[2] for x in rows if x[1] == "W=streaks"]
    print(f"  {t}: W=12 bound {min(s12):.3f}-{max(s12):.3f};  W=#streaks bound {min(sW):.3f}-{max(sW):.3f}")

# ---- AV / ideal-cache bound on all 233 blocks
print("\n## AV / ideal-cache lower bound, all 233 blocks (per-block N = identifier visits; B = 64 B lines)")
print("T(N; M, s) = F * max(1, log_{M/B} F) if N*s > M else F (compulsory), F = ceil(N*s/64) lines")
print("| item s | level M | transfers x1 | per probe | blocks over M | ms at 1.33 ns/line (L2 MLP) | ms at 0.384 ns/line (seq L1/L2) |")
print("|---:|---|---:|---:|---:|---:|---:|")
av = {}
for s in (0.5, 2.0, 3.0, 4.0):
    for Mname, M in (("L1 32K", 32768), ("L2 256K", 262144), ("L3 2M", 2 * 2**20)):
        tot = 0.0
        over = 0
        for Nb in allNI:
            F = math.ceil(Nb * s / 64)
            if Nb * s > M:
                over += 1
                tot += F * max(1.0, math.log(F) / math.log(M / 64))
            else:
                tot += F
        av[(s, Mname)] = tot
        print(f"| {s} | {Mname} | {tot:,.0f} | {tot / NI_X1:.4f} | {over} | {tot * P['L2'] / 1e6:.3f} | {tot * P['seq_l1l2_B'] * 64 / 1e6:.3f} |")


# ---- price ladder
def probe_ns(f1, f2, pl1=P["L1"], pl2=P["L2"], pl3=P["L3"]):
    return (1 - f1) * pl1 + (f1 - f2) * pl2 + f2 * pl3


print("\n## Price ladder for the identifier core (x1 ms over 11,467,407 probes; probe = (1-f1)*L1 + (f1-f2)*L2 + f2*L3,")
print("##   identifier-core C2 model calibrated to Open's chase within 2%; 'warm' removes compulsory L2 misses)")
print("| strategy | f1 | f2 | ns/probe cold | ms cold | ns warm | ms warm | Links room (15.07 - ms warm) | per other visit ns | TQ+B room (21.59 - ms warm) | per other visit ns |")
print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
ladder = []


def add(name, f1, f2, warm_comp, pl1=P["L1"]):
    cold = probe_ns(f1, f2, pl1=pl1)
    f2w = max(0.0, f2 - warm_comp)
    warm = probe_ns(f1, f2w, pl1=pl1)
    ms_c, ms_w = cold * NI_X1 / 1e6, warm * NI_X1 / 1e6
    room_l = CAP_LINKS - D1 - ms_w
    room_t = CAP_TQB - D1 - NI_X1 * P["wire_floor"] / 1e6 - ms_w
    ladder.append((name, ms_w, room_l, room_t))
    print(f"| {name} | {f1:.3f} | {f2:.3f} | {cold:.3f} | {ms_c:.2f} | {warm:.3f} | {ms_w:.2f} | {room_l:+.2f} | {room_l * 1e6 / OTHER_VISITS:.3f} | {room_t:+.2f} | {room_t * 1e6 / OTHER_VISITS:.3f} |")


add("P6 as used (every probe an L2 MLP hop)", 1.0, 0.0, 0.0)
for t in CT[:3]:
    for o in ("lanes12", "lockstep_unsorted", "lockstep"):
        for pol in ("lru", "opt"):
            v = fr[(t, o)]
            add(f"{t} {o} {pol.upper()}", v[f"{pol}512"], v[f"{pol}4096"], comp[t])
for t in CT[:3]:
    for o in ("lanes12", "lockstep_unsorted"):
        v = fr[(t, o)]
        comp_t = strat(lambda r, c, t=t: c["res"][t]["F_lines"] / c["NI"])[1]
        add(f"typical stratum only: {t} {o} LRU", v["lru512_t"], v["lru4096_t"], comp_t)
v = fr[("I@2B", "lockstep")]
add("I@2B lockstep OPT, L1 hit at chase_k4 0.450", v["opt512"], v["opt4096"], comp["I@2B"], pl1=P["chase_k4"])
v = fr[("I@0.5B", "lanes12")]
add("I@0.5B (L1-resident) probe at L1 price only", v["lru512"], v["lru4096"], comp["I@0.5B"])

print("\n## Non-probe strategies (cited rows; x1 ms for 11,467,407 identifier items)")
lines = [
    ("I/O floor, AV at L1 for s=2 B, priced 1.33 ns/line", av[(2.0, "L1 32K")] * P["L2"] / 1e6),
    ("I/O floor, AV at L1 for s=0.5 B, priced 1.33 ns/line", av[(0.5, "L1 32K")] * P["L2"] / 1e6),
    ("distribution pass at seq rows (read+write 4 B items, 0.006 ns/B), 1 pass", NI_X1 * 8 * P["seq_l1l2_B"] / 1e6),
    ("distribution pass at radix_pass_4b 2.9 ns/item (10T), 1 pass", NI_X1 * P["radix4"] / 1e6),
    ("distribution pass at radix_pass_4b 2.1 ns/item (1T), 1 pass", NI_X1 * P["radix4_1T"] / 1e6),
    ("L1-resident select per step: sel64_ref 0.745 + L1 probe 0.67", NI_X1 * (P["sel64"] + P["L1"]) / 1e6),
    ("L1-resident rank per step: rank512 5.07", NI_X1 * P["rank512"] / 1e6),
    ("list ranking, VM sort-floor 12.19 ns/elem (reject-only)", NI_X1 * 12.19 / 1e6),
]
for name, ms in lines:
    print(f"  {name}: {ms:.2f} ms  (Links room {CAP_LINKS - D1 - ms:+.2f})")

print("\n## Thresholds")
print(f"  Links->Output: identifier core must be > {CAP_LINKS - D1:.2f} ms alone = {(CAP_LINKS - D1) * 1e6 / NI_X1:.3f} ns/probe to close it by itself")
print(f"  ThinQ+Bands->Output: > {CAP_TQB - D1 - NI_X1 * P['wire_floor'] / 1e6:.2f} ms (after identifier wiring at the 10T floor {NI_X1 * P['wire_floor'] / 1e6:.2f})"
      f" = {(CAP_TQB - D1 - NI_X1 * P['wire_floor'] / 1e6) * 1e6 / NI_X1:.3f} ns/probe")
print(f"  other visits: {OTHER_VISITS:,}; at the L1 probe price 0.67 they need {OTHER_VISITS * 0.67 / 1e6:.2f} ms, at chase_k4 0.450 {OTHER_VISITS * 0.45 / 1e6:.2f} ms")

# ---- content-family counting bound (AV information argument, indivisible records)
print("\n## Counting bound for the actual content family (<= 4 bits per unique identifier byte)")
bits = 4 * u8 * NI_X1
print(f"  order information to resolve <= 4 x {u8 * NI_X1:,.0f} unique bytes = {bits / 1e6:.1f} Mbit x1")
Nb = float(np.median(allNI))
for s in (4.0, 2.0, 1.0):
    Bp = 64 / s
    Mrec = 32768 / s
    per = math.log2(Nb / Bp) + Bp * math.log2(math.e * Mrec / Bp)
    tr = bits / per
    print(f"  s={s:g} B at L1: <= {per:.0f} bits per transfer -> >= {tr:,.0f} transfers = {tr * P['L2'] / 1e6:.3f} ms at 1.33 ns/line")

# ---- control, re-layout and cap comparison (identifier-core D2 line items; ESTIMATE rows labelled)
STREAKS = 291_251  # census-tour 2.2, >= 32 streaks x1
K_ROWS, K_STRETCH, K_STITCH, K_BANDS = 19_247_353, 2_613_914, 7_320_228, 827_858  # identifier-core C1/D2
lad = {name: ms for name, ms, _, _ in ladder}
core_o = lad["I@2B lockstep_unsorted LRU"]
core_d = lad["K@3B lockstep_unsorted LRU"]
core_open = lad["R@4B lanes12 LRU"]
core_env = lad["I@2B lockstep OPT, L1 hit at chase_k4 0.450"]
ctl_o = STREAKS * 3.65 / 1e6  # one branch_miss per streak exit (i9p:5146)
rel_o = (NI_X1 * 6 * P["seq_l1l2_B"] / 1e6, NI_X1 * P["wire_row"] / 1e6)  # ESTIMATE seq 6 B/row, or wire_row
ctl_d = (K_ROWS * 0.10 / 1e6, K_STRETCH * 3.65 / 1e6)  # D2 phase-1 lane refill opt (ESTIMATE 0.10) / meas
rel_d = (K_ROWS * 7 * P["seq_l1l2_B"] / 1e6, K_ROWS * P["wire_row"] / 1e6)  # ESTIMATE seq 7 B/row (translation free), or wire_row
sti_d = (K_STITCH * 0.10 / 1e6, K_STITCH * 0.15 / 1e6)  # D2 stitch-list append ESTIMATE
band_d = (K_BANDS * 0.60 / 1e6, K_BANDS * 0.67 / 1e6)  # D2 per-band F-bucket offset in wiring, hop_l1
others = OTHER_VISITS * P["chase_k4"] / 1e6  # cheapest cited dependent probe per non-identifier visit (1T, L1-hot)
room_L = CAP_LINKS - D1
room_T = CAP_TQB - D1 - 26_567_581 * P["wire_floor"] / 1e6
print("\n## Control / re-layout (ms x1)")
print(f"  oracle I@2B: exits {ctl_o:.2f}; re-layout {rel_o[0]:.2f} / {rel_o[1]:.2f}")
print(f"  decidable K@3B: lane refill {ctl_d[0]:.2f} / {ctl_d[1]:.2f}; re-layout {rel_d[0]:.2f} / {rel_d[1]:.2f}; stitch {sti_d[0]:.2f} / {sti_d[1]:.2f}; per-band offset {band_d[0]:.2f} / {band_d[1]:.2f}")
print(f"  other visits {OTHER_VISITS:,} x chase_k4 0.450 = {others:.2f} ms")
print(f"\n## Cap comparison: room = Links {room_L:.2f} (28.92 - D1) / ThinQ+Bands {room_T:.2f} (37.91 - D1 - wiring of all 26,567,581 rows at 0.2151)")
print("| frame | identifier-core strategy | core ms (lo / hi) | room - core | per other visit ns | core + others at 0.450 vs room |")
print("|---|---|---|---:|---:|---:|")
def row(frame, name, lo, hi, room):
    print(f"| {frame} | {name} | {lo:.2f} / {hi:.2f} | {room - lo:+.2f} | {(room - lo) * 1e6 / OTHER_VISITS:.3f} | {room - lo - others:+.2f} |")
row("Links", "AV I/O floor (s=0.5 B .. 4 B at L1)", av[(0.5, "L1 32K")] * P["L2"] / 1e6, av[(4.0, "L1 32K")] * P["L2"] / 1e6, room_L)
row("Links", "lower envelope I@2B lockstep OPT + chase_k4 hits, no control (unrealisable)", core_env, core_env + ctl_o, room_L)
row("Links", "oracle I@2B W lanes LRU + exits + re-layout", core_o + ctl_o + rel_o[0], core_o + ctl_o + rel_o[1], room_L)
row("Links", "Open's links R@4B lanes12 LRU warm (C2 shared-cache 1.379 ns: 15.81)", core_open, 1.379 * NI_X1 / 1e6, room_L)
row("Links", "decidable K@3B W lanes LRU + refill + re-layout + stitch", core_d + ctl_d[0] + rel_d[0] + sti_d[0], core_d + ctl_d[1] + rel_d[1] + sti_d[1], room_L)
row("TQ+B", "AV I/O floor", av[(0.5, "L1 32K")] * P["L2"] / 1e6, av[(4.0, "L1 32K")] * P["L2"] / 1e6, room_T)
row("TQ+B", "lower envelope (unrealisable)", core_env, core_env + ctl_o, room_T)
row("TQ+B", "oracle I@2B W lanes LRU + exits (wiring writes the table)", core_o + ctl_o, core_o + ctl_o, room_T)
row("TQ+B", "Open's links R@4B lanes12 LRU warm / C2 1.379", core_open, 1.379 * NI_X1 / 1e6, room_T)
row("TQ+B", "decidable K@3B W lanes LRU + refill + stitch + per-band offset", core_d + ctl_d[0] + sti_d[0] + band_d[0], core_d + ctl_d[1] + sti_d[1] + band_d[1], room_T)

# ---- P10.2 realisation applied to the per-streak / per-stretch control (VM-measured 15-20 ns per band start of
#      data-dependent control; used only in the rejecting direction)
print("\n## P10.2-realised control (15-20 ns per lane refill / streak exit; rejection direction only)")
ctl_o_r = (STREAKS * 15 / 1e6, STREAKS * 20 / 1e6)
ctl_d_r = (K_STRETCH * 15 / 1e6, K_STRETCH * 20 / 1e6)
print(f"  oracle exits {ctl_o_r[0]:.2f}-{ctl_o_r[1]:.2f} ms; decidable refills {ctl_d_r[0]:.2f}-{ctl_d_r[1]:.2f} ms")
row("Links", "oracle I@2B W lanes LRU + P10.2 control + re-layout (seq)", core_o + ctl_o_r[0] + rel_o[0], core_o + ctl_o_r[1] + rel_o[1], room_L)
row("Links", "lower envelope + P10.2 control", core_env + ctl_o_r[0], core_env + ctl_o_r[1], room_L)
row("TQ+B", "oracle I@2B W lanes LRU + P10.2 control", core_o + ctl_o_r[0], core_o + ctl_o_r[1], room_T)
row("TQ+B", "lower envelope + P10.2 control", core_env + ctl_o_r[0], core_env + ctl_o_r[1], room_T)
row("TQ+B", "decidable K@3B + P10.2 refills + stitch + per-band offset", core_d + ctl_d_r[0] + sti_d[0] + band_d[0], core_d + ctl_d_r[1] + sti_d[1] + band_d[1], room_T)
