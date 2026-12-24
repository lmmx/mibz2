"""kempa-lz: price Kempa SODA 2019's decoder-relevant machinery on Wikidata x1 (233 Open blocks).

Inputs (all measured here or cited): K233-{fit,held}.tsv (K_tau, KT_tau, all 233 blocks), summary17.txt
(residual walks = (tau-1)/2, s7.3 quantities), census-text z = 5,824,154 (map/census-text.md s0.1).
Prices: cost map 0.5.35 atlas primitives ns_10t via research/cost-map/plan.py (map/prices.md s4):
  rand_hop_mlp_open_l2 1.33, rand_hop_mlp_open_l3 4.45 (> 256 KiB, ~3.15 lanes), rand_hop_l2_128k 3.91,
  rand_hop_l3_1m 21.27 (10 threads, i9f:6), radix_pass_4b 2.90 (per item per 8-11 bit pass), pass1_thin_run
  0.86, word_copy_le16 0.52, word_copy_chunk32_byte 0.017. Catalogue psum_avx2 0.296/run is 1T (labelled).
Budgets: map/prices/holes.json via map/prices/price_body.py (Runs -> Output bar 180.85 pf / 260.99 direct;
10 GB/s caps 119.16 / 90.72); F1 constructor ceiling 83.32 direct / 58.10 pf (map/census-text.md s0.2).

usage: python3 -B price_kempa.py
"""
from __future__ import annotations

import csv
import io
import contextlib
import json
import math
import sys

HERE = "/home/user/mibz2/research/inversion-discovery/rounds/R1/kempa-lz"
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/prices")
with contextlib.redirect_stdout(io.StringIO()):
    import price_body as PB  # noqa: E402

rows = []
for fn in ("K233-fit.tsv", "K233-held.tsv"):
    with open(f"{HERE}/{fn}") as f:
        rows += [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f, delimiter="\t")]
NB = len(rows)
N = sum(r["n"] for r in rows)
R = sum(r["r"] for r in rows)
M = sum(r["m"] for r in rows)
TAUS = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64]
K = {t: sum(r[f"K{t}"] for r in rows) for t in TAUS}
KT = {t: sum(r[f"KT{t}"] for r in rows) for t in TAUS}
Z = 5_824_154  # census-text exact greedy LZ77 phrases, 233 blocks
BANDS = 827_858
assert NB == 233 and N == 209_697_662 and R == 15_141_602 and M == 26_567_581

ns = {k: PB.P.price_ops_ms_x1({k: 1_000_000}, "10t_par_fused")[0] for k in (
    "rand_hop_mlp_open_l1", "rand_hop_mlp_open_l2", "rand_hop_mlp_open_l3", "rand_hop_l2_128k", "rand_hop_l3_1m",
    "radix_pass_4b", "pass1_thin_run", "word_copy_le16", "word_copy_chunk32_byte")}
PSUM_1T = 0.296  # primitive-catalogue psum_avx2 per run, 1T (map/prices.md s5) -- optimistic base price
SETTLE_PF = 0.24 * 60.427  # fused RLE1+CRC share of spell_settle (map/prices.md s0, s7)
STORES = 3.56
CRC = 10.09
BUD = dict(F2_pf=180.85, F2_di=260.99, cap_pf=119.16, cap_di=90.72, F1_di=83.32, F1_pf=58.10)
L2_BYTES = 256 * 1024  # i9 L2


def ms(count, price_ns):
    return count * price_ns / 1e6


def ws_bytes(t):
    """minimal per-block working set of a walkable LF^t: cut bitmap (n bits) + >= 20 bits per piece"""
    nb = N / NB
    return nb / 8 + (KT[t] / NB) * 20 / 8


out = {"n": N, "r": R, "m": M, "z": Z, "ns": ns}
print(f"233 blocks: n {N:,} r {R:,} m {M:,} z {Z:,} (n/z {N / Z:.2f}); prices ns_10t {json.dumps({k: round(v, 3) for k, v in ns.items()})}")

# ---------------------------------------------------------------- A. Kempa as written (smallest practical parameters)
t1, beta, t3 = 16, 8, 16
res = (t1 - 1) / 2  # measured residual mean (summary17.txt: 7.505 run heads, 7.509 LZ starts)
near8 = 0.1817  # rows within beta-1 of a run head, beta = 8 (summary17.txt)
zero8 = 0.148  # share of n/beta blocks with LF-distance 0 (summary17.txt)
sa_q = res + (res + 1)  # one SA query: Delta LF probes + Delta + 1 sample-membership tests (bitmap, 1 probe each)
A = {
    "S1a R_tau by Psi from run starts (0.97 K_16, measured Qsum/K)": 0.97 * K[t1],
    "S1a sort R_tau (2 radix passes per cut)": 2 * K[t1],
    "S1b LF^tau at each tau-run start (tau LF each; Kempa: tau^2 r)": t1 * K[t1],
    "S1c walk n/tau LF^tau, binary search over K_tau each (log2 K/block)": (N / t1) * math.log2(K[t1] / NB),
    "S1c sort samples L_SA (2 radix passes)": 2 * N / t1,
    "S2 SA at rows near run heads (boundary-window minima)": near8 * N * sa_q,
    "S2 LF-distance per block (<= tau2 = 16 LF + RMQ per step, zero share 14.8%)": (N / beta) * (1 - zero8) * 16 * 2,
    "S2 s6.2 ISA pairs at irreducible positions every tau2 (n/tau2 ISA queries)": (N / 16) * res,
    "S3 tau3-run names: tau3 LF per tau3-run + LSD sort tau3 passes": 2 * t3 * K[t3],
    "S4 per phrase: ISA + PSV/NSV (beta SA queries, RMQ) + 2 LCE (2 ISA, names, tau3 Psi)":
        Z * (res + beta * sa_q + 17 + 2 * res + 2 * (N / Z) / t3 + 2 * t3),
}
tA = sum(A.values())
print("\nA. Kempa Thm 7.4 as written, tau1 = 16, beta = 8, tau3 = 16 (unit = one probe/item; counts x1, / n):")
for k, v in A.items():
    print(f"  {v / N:8.3f} n  {k}")
print(f"  {tA / N:8.3f} n  TOTAL = {tA / (0.35136 * N):.0f}x #4007's one-pass 0.351 probes/row;"
      f" at the impossible L2-MLP price {ms(tA, ns['rand_hop_mlp_open_l2']):,.0f} ms x1 vs Runs->Output {BUD['F2_pf']} pf")
out["A_kempa_as_written_probes_per_row"] = tA / N

# ---------------------------------------------------------------- B. F1: phrase-start ranks only (Open construction kept)
print("\nB. F1 floor: ranks at LZ77 phrase starts = previous phrase ends (unlabelled LF^tau + walk + residuals);")
print("   sources and lengths NOT charged (the ceiling 83.32 direct / 58.10 pf also had to pay them).")
print("   tau | probes/n = KT + n/tau + z(tau-1)/2 | per phrase end | ms @L2-MLP 1.33 (inadmissible) | ms @ admissible"
      " (stream 2.90 discovery, L3-dep 21.27 walk, L3-MLP 4.45 residual) | WS KiB/block")
F1 = {}
for t in TAUS[1:]:
    cnt = KT[t] + N / t + Z * (t - 1) / 2
    opt = ms(cnt, ns["rand_hop_mlp_open_l2"])
    adm = ms(KT[t], ns["radix_pass_4b"]) + ms(N / t, ns["rand_hop_l3_1m"]) + ms(Z * (t - 1) / 2, ns["rand_hop_mlp_open_l3"])
    F1[t] = dict(probes_per_row=cnt / N, per_phrase=cnt / Z, opt_ms=opt, adm_ms=adm, ws_kib=ws_bytes(t) / 1024)
    print(f"  {t:3d} | {cnt / N:.4f} | {cnt / Z:6.2f} | {opt:7.1f} | {adm:7.1f} | {ws_bytes(t) / 1024:6.0f}")
bt = min(F1, key=lambda t: F1[t]["probes_per_row"])
be_di = BUD["F1_di"] * 1e6 / (F1[bt]["probes_per_row"] * N)
be_pf = BUD["F1_pf"] * 1e6 / (F1[bt]["probes_per_row"] * N)
print(f"  min probes at tau = {bt}: {F1[bt]['probes_per_row']:.4f} n = {F1[bt]['per_phrase']:.2f} probes per phrase end;"
      f" break-even price {be_di:.3f} ns (direct) / {be_pf:.3f} ns (pf) per probe < L2-MLP 1.33 < L3-MLP 4.45")
print(f"  best admissible: {min(v['adm_ms'] for v in F1.values()):.1f} ms vs ceiling {BUD['F1_di']} direct ->"
      f" {min(v['adm_ms'] for v in F1.values()) / BUD['F1_di']:.2f}x")
out["F1"] = {"min_tau": bt, **F1[bt], "break_even_ns_direct": be_di, "break_even_ns_pf": be_pf,
             "best_admissible_ms": min(v["adm_ms"] for v in F1.values())}

# ---------------------------------------------------------------- C. F2: whole Runs -> Output, labelled fixed-power walk
print("\nC. F2 floor: labelled LF^tau walk decoder (= decoder-relevant Kempa core = #4007 family), Runs -> Output pf.")
print("   ops: base per run + discovery K_tau + walk n/tau + word per query + label per record + stores + settle")
print("   tau | KiB/blk | OPT (all 1.33, base 0.296 1T, records/labels free) | MLP (stream 2.90, walk L3-MLP 4.45, CONDITIONAL)"
      " | DEP (stream 2.90, walk L3-dep 21.27) | DEP-1T-latency (walk 10.32)")
F2 = {}
for t in TAUS[1:]:
    fl = STORES + SETTLE_PF
    opt = ms(R, PSUM_1T) + ms(K[t] + N / t, ns["rand_hop_mlp_open_l2"]) + STORES + CRC
    lab = ms(K[t] * math.ceil(t / 16), ns["word_copy_le16"]) + ms(N / t, ns["word_copy_le16"])
    base = ms(R, ns["pass1_thin_run"])
    disc = ms(K[t], ns["radix_pass_4b"])
    mlp = base + disc + ms(N / t, ns["rand_hop_mlp_open_l3"]) + lab + fl
    dep = base + disc + ms(N / t, ns["rand_hop_l3_1m"]) + lab + fl
    dep1 = base + disc + ms(N / t, 10.32) + lab + fl
    F2[t] = dict(opt=opt, mlp=mlp, dep=dep, dep1t=dep1, ws_kib=ws_bytes(t) / 1024)
    print(f"  {t:3d} | {ws_bytes(t) / 1024:6.0f} | {opt:7.1f} | {mlp:7.1f} | {dep:7.1f} | {dep1:7.1f}")
for sc in ("opt", "mlp", "dep", "dep1t"):
    tb = min(F2, key=lambda t: F2[t][sc])
    print(f"  {sc:5s}: min {F2[tb][sc]:6.1f} ms at tau {tb}  (bar {BUD['F2_pf']}, 10 GB/s cap {BUD['cap_pf']})")
    out[f"F2_{sc}"] = dict(tau=tb, ms=F2[tb][sc])
be2 = (BUD["F2_pf"] - STORES - CRC - ms(R, PSUM_1T)) * 1e6 / min(K[t] + N / t for t in TAUS[1:])
print(f"  break-even uniform probe price for F2 (pf bar, floors only): {be2:.2f} ns; for the 10 GB/s cap:"
      f" {(BUD['cap_pf'] - STORES - CRC - ms(R, PSUM_1T)) * 1e6 / min(K[t] + N / t for t in TAUS[1:]):.2f} ns")
print(f"  L2 residency (plain layout: n-bit cut bitmap + 20 bits/piece): > 256 KiB for every tau >= 2 "
      f"(tau 2: {ws_bytes(2) / 1024:.0f} KiB, tau 4: {ws_bytes(4) / 1024:.0f} KiB)")


def ws_entropy(t):
    """information-theoretic per-block floor of an UNLABELLED walkable LF^t: cut set as a subset of n rows
    (K log2(e n / K) bits) + piece destinations as a permutation of KT pieces (KT log2(KT / e) bits)"""
    nb, k, kt = N / NB, K[t] / NB, KT[t] / NB
    return (k * math.log2(math.e * nb / k) + kt * math.log2(kt / math.e)) / 8


print("  L2-gated scenario (entropy-coded structure with FREE decoding; walk at L2-dependent 3.91 if it fits 256 KiB,"
      " else L3-dependent 21.27; discovery at L2-MLP 1.33 / stream 2.90; floors only):")
L2G = {}
for t in TAUS[1:]:
    fits = ws_entropy(t) <= L2_BYTES
    walk = ms(N / t, ns["rand_hop_l2_128k"] if fits else ns["rand_hop_l3_1m"])
    disc = ms(K[t], ns["rand_hop_mlp_open_l2"] if fits else ns["radix_pass_4b"])
    L2G[t] = dict(ws_ent_kib=ws_entropy(t) / 1024, fits=fits, ms=ms(R, PSUM_1T) + disc + walk + STORES + CRC)
    print(f"    tau {t:3d}: entropy WS {ws_entropy(t) / 1024:6.0f} KiB {'fits L2' if fits else 'L3    '} -> {L2G[t]['ms']:7.1f} ms")
tb = min(L2G, key=lambda t: L2G[t]["ms"])
print(f"    min {L2G[tb]['ms']:.1f} ms at tau {tb} vs bar {BUD['F2_pf']} / 10 GB/s cap {BUD['cap_pf']}")
out["F2_L2gated"] = dict(tau=tb, **L2G[tb])
out["F2_break_even_ns"] = be2

# the most favourable admissible F2 body through the shared verdict (pf + direct, wall, 10 GB/s)
tb = min(F2, key=lambda t: F2[t]["mlp"])
body = {"pass1_thin_run": R, "radix_pass_4b": K[tb], "rand_hop_mlp_open_l3": N / tb,
        "word_copy_le16": K[tb] * math.ceil(tb / 16) + N / tb, "word_copy_chunk32_byte": N}
settle = {"par_fused": {"settle (0.24 x spell_settle)": SETTLE_PF}, "direct": {"settle rle1+crc direct": 3.628 + 12.752}}
print(f"\nD. shared verdict, most favourable F2 body (tau {tb}, walk at L3-MLP: CONDITIONAL on >= 3-way cross-block interleave):")
with contextlib.redirect_stdout(io.StringIO()):
    v = PB.verdict(("Runs",), ("Output",), body, custom_ms=settle)
for route in ("par_fused", "direct"):
    x = v[route]
    print(f"  {route}: body {x['body_ms_x1']} ms vs budget {x['budget_ms_x1']} (margin {x['margin_ms_x1']}), wall x4 {x['wall_x4_body']} ms,"
          f" {x['gb_s']} GB/s, 10 GB/s cap {x['ten_gbs_body_cap_ms_x1']}")
out["D_verdict"] = {r: {k: v[r][k] for k in ("body_ms_x1", "budget_ms_x1", "margin_ms_x1", "gb_s", "ten_gbs_body_cap_ms_x1")}
                    for r in ("par_fused", "direct")}

# ---------------------------------------------------------------- E. #4007 comparison and structure ratios
print("\nE. comparison: #4007 one-pass 16-step 0.35136 probes/row + 0.54704 rank ops/row (LTA README);"
      f" floor here (K_16 + n/16)/n = {(K[16] + N / 16) / N:.4f}, min over tau (K + n/tau)/n = {min((K[t] + N / t) / N for t in TAUS[1:]):.4f};"
      f" K_12/bands = {K[12] / BANDS:.1f}x, K_12/m = {K[12] / M:.3f}")
with open(f"{HERE}/price_kempa.json", "w") as f:
    json.dump(out, f, indent=1, default=float)
