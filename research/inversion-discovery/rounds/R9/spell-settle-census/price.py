"""R9 spell-settle-census: price the census (build-free arithmetic).

Inputs: census8_totals.json (this directory; 8 fresh blocks, exact replay), x1 counts from map/prices.md s1 and
the 233-block literal census (R2 identifier-core C5 = census-tour), budgets from rounds/R6/RANKING/frontier.out.
Every price is a cited row; labelled items are marked [LABEL].
usage: python3 price.py > price.out
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
t = json.load(open(os.path.join(HERE, "census8_totals.json")))

GHZ = 4.881                                   # i9 10T clock (frontier basis, R6 frontier.py)
# ---- x1 counts (map/prices.md s1; R2 identifier-core C5 / census-tour for literals) ----
m, n, N, LONG = 26_567_581, 209_697_662, 209_691_304, 1_707_792
LIT = 21_672_913
INL = m - LIT - LONG
LIT_STREAKS_X1 = 2_459_412                    # identifier-core spell_all233.txt
PACK16_X1, PACK8_X1 = 11_122_128, 15_242_688  # same (greedy, 233 blocks)
EVAC = 8_143_545                              # block-costs.tsv evac_codes (Track T)
LONG_BYTES_X1 = 170_461_048                   # R2 settle-algebra all233 (long visits > 16 B)
# ---- prices (map/prices.md rows) ----
MISS = 3.65            # branch_miss 10T, i9p:5146 H (17.8 cyc)
LE16 = 0.52            # word_copy_le16 10T per word, i9p:4975 H
LONGV = 9.43           # long visit 10T (mean 99.8 B), release-prices:43 H (measured #3877)
CHUNK = 0.017          # word_copy_chunk32_byte 10T per byte, i9p:4989 M; = byte-store floor s0
OP = 0.175 * 1.0846    # cmp8_ssse3 0.175/run x 1T->10T clock (s5, i9p:5244) [LABEL proxy: one vector compare/test]
REC16 = 16 * CHUNK     # record write + read, 16 B at L1 byte price (R2 settle-algebra convention)
SETTLE = dict(floor=14 / 64 / GHZ,        # i9f spell_settle basis: p5 settle-crc 14 cyc/64 B
              crc10t=0.0608,              # crc_unfused_byte 10T, i9p:5234 H
              pfmodel=0.24 * 60.427e6 / N,  # fused settle = 0.24 x spell_settle pf (prices.md s0/s3)
              atlas=0.095)                # settle_l1_byte 10T (fused RLE1+CRC in L1 tiles), i9p:5220 H
# decomposition of the long-visit row's own source record (#3877 PMU round 4, dead-ends.tsv:257;
# docs/journal/2026-12-22-long-visit-residual.md): cycles per LONG visit, x1, 0.5.35 kernel [LABEL]
PMU = dict(short=2.98, long=46.8, floor=19.4, ordering=20.5, bytes=6.9, local=1.58, miss_cyc=25.0, mis_per_long=1.10)
# frontier floor basis A (R6 frontier.out F0)
F_SHORT = 2.05 / GHZ   # llvm-mca 2.05 cyc per visit
F_LONGX = 6.385        # long extra ns
# budgets (R6 frontier.out per-stage tables), ns per visit
BUD = {"T2 uniform": 1.5259, "T2 rest-at-floors": 2.1873, "T1 uniform": 1.3854, "T1 rest-at-floors": 1.8346}
STALE = 2.275          # pf spell_settle stage, prices.md s3 (stale)

out = []
P = out.append


def ms(count, ns):
    return count * ns / 1e6


def cyc(ns_per_visit):
    return ns_per_visit * GHZ


c8m, c8l = t["m"], t["visits_long"]
fl = LONG / m
P("== 0. scale: 8-block census vs x1 ==")
P(f"8 blocks: m {c8m:,}, long share {c8l / c8m:.4f} (x1 {fl:.4f}), literal share {t['visits_literal'] / c8m:.4f} "
  f"(x1 {LIT / m:.4f}); greedy pack16 {t['pack16_greedy'] / c8m:.4f} m (x1 {PACK16_X1 / m:.4f}), pack8 "
  f"{t['pack8_greedy'] / c8m:.4f} (x1 {PACK8_X1 / m:.4f}); long mean {t['bytes_long'] / c8l:.1f} B (x1 {LONG_BYTES_X1 / 1_708_133:.1f})")
sc = {4: PACK16_X1 / m / (t["pack16_greedy"] / c8m), 8: PACK8_X1 / m / (t["pack8_greedy"] / c8m)}
sc[16] = sc[4]
P(f"[LABEL] per-visit literal shares scaled to x1 by the greedy-pack ratio x1/8-block: G=8 {sc[8]:.3f}, G=4/16 {sc[16]:.3f}; "
  "per-long-visit ratios applied to x1 LONG unchanged")

# ---------------------------------------------------------------------------------------------------
P("\n== 1. spell_settle today, by price basis (x1 ms; cyc/visit at 4.881 GHz) ==")
spell_H = ms(m - LONG, LE16) + ms(LONG, LONGV)
spell_PMU = ((m - LONG) * PMU["short"] + LONG * PMU["long"]) / GHZ / 1e6
spell_F = ms(m, F_SHORT) + ms(LONG, F_LONGX)
evac = ms(EVAC * 2, CHUNK)
P(f"spelling, H rows: short {m - LONG:,} x le16 {LE16} + long {LONG:,} x {LONGV} = {spell_H:.2f} ms ({cyc(spell_H * 1e6 / m):.3f} cyc/visit)")
P(f"spelling, PMU in-situ cycles [LABEL] (2.98 / 46.8 cyc at 4.881 GHz): {spell_PMU:.2f} ms ({cyc(spell_PMU * 1e6 / m):.3f})")
P(f"spelling, frontier floor A: {spell_F:.2f} ms ({cyc(spell_F * 1e6 / m):.3f})")
P(f"Track T evacuation: {EVAC:,} codes x 2 B x {CHUNK} = {evac:.2f} ms (included in the H and PMU totals below)")
for k, v in SETTLE.items():
    P(f"settle basis {k:8s} {v:.5f} ns/B -> {ms(N, v):.2f} ms ({cyc(ms(N, v) * 1e6 / m):.3f} cyc/visit)")
P(f"stale stage (frontier 'today'): {ms(m, STALE):.2f} ms ({cyc(STALE):.2f} cyc/visit)")

# ---------------------------------------------------------------------------------------------------
P("\n== 2. structural lower bound for visit-wise word emission (model VW; port/issue floor) ==")
fl8 = c8l / c8m
ceil32_x1 = (LONG_BYTES_X1 / 1_708_133) / 32 + (t["long_ceil32_units"] / c8l - t["bytes_long"] / c8l / 32)
varpack_x1 = LIT_STREAKS_X1 * (t["lit_varpack16_stores"] / t["lit_streaks"])
st_lit = varpack_x1 / m
st_inl = INL / m
st_long = fl * ceil32_x1
stores = st_lit + st_inl + st_long
loads = st_inl + st_long + 1 / 16
uops = stores + loads + 5 / 16 + 1 / 16
P(f"stores/visit >= literal packs {st_lit:.4f} (one 16 B store per <= 16 consecutive literal codes: {varpack_x1:,.0f} x1) "
  f"+ inline {st_inl:.4f} + long ceil(l/32) {st_long:.4f} (mean {ceil32_x1:.3f} units) = {stores:.4f}; byte floor n/32/m = {n / 32 / m:.4f}")
P(f"loads/visit >= inline {st_inl:.4f} + long {st_long:.4f} + codes 1/16 = {loads:.4f}; issue uops >= stores + loads + "
  f"vector prefix sum 5/16 + pack 1/16 = {uops:.4f}")
sp_bound = max(stores / 1.0, loads / 2.0, uops / 4.0)
crc_bound = 14 / 64 * N / m
P(f"spelling bound = max(stores/1, loads/2, uops/4) = {sp_bound:.3f} cyc/visit (store port binds); CRC p5 bound {crc_bound:.3f}")
ctl = t["class_changes"] / c8m
P(f"control: class changes {ctl:.4f}/visit (8 blocks; LONG/short {t['long_transitions'] / c8m:.4f}, literal/non-literal "
  f"{t['lit_nonlit_transitions'] / c8m:.4f}); branch-free partition >= 1 select uop/visit = +0.25 cyc [LABEL]")
vw = crc_bound + sp_bound + 0.25
P(f"VW lower bound (additive, no mispredicts): {vw:.3f} cyc/visit = {vw / GHZ * m / 1e6:.2f} ms x1 "
  f"(vs floor A 5.78, T1 6.76, T2 7.45): forced work leaves {6.76 / vw:.2f}x / {7.45 / vw:.2f}x headroom")

# ---------------------------------------------------------------------------------------------------
P("\n== 3. count levers (x1 ms saved, + = saving), priced at H rows and at floor cycles ==")
levers = {}
P("L1 literal grid packing (one data-dependent 'all G literal?' branch per G codes; packed group = 2G B code load +")
P("   compare + pack + store at chunk32 x 2G B; mispredicts = gshare12 model count; test = OP per group)")
for G in (4, 8, 16):
    vis = t[f"grid{G}_all_literal"] * G / c8m * m * sc[G]
    mis = t[f"grid{G}_branch_mis_gshare12"] / c8m * m * sc[G]
    saved = ms(vis, LE16)
    pack = ms(vis / G, CHUNK * 2 * G)
    test = ms(m / G, OP)
    miss = ms(mis, MISS)
    net = saved - pack - test - miss
    # floor version: saved visit at floor 2.05 cyc; packed group 4 uops / 4-wide = 1 cyc; test 1 uop
    saved_f = vis * 2.05 / GHZ / 1e6
    net_f = saved_f - (vis / G) * 1.0 / GHZ / 1e6 - (m / G) * 0.25 / GHZ / 1e6 - ms(mis, MISS)
    levers[f"L1 grid{G}"] = (net, net_f)
    P(f"  G={G:2d}: packed visits {vis:,.0f} ({vis / m:.3f} m); saved {saved:.2f} - pack {pack:.2f} - test {test:.2f} - "
      f"mispredicts {mis:,.0f} x {MISS} = {miss:.2f} -> net H {net:+.2f} ms; at floor cycles {net_f:+.2f} ms; "
      f"with 25-cyc mispredicts [LABEL] {net - ms(mis, 25 / GHZ - MISS):+.2f}")
P("  realisation evidence (VM, reject-only): SWAR4 4-code branchy fast-skip +156k mispredicts, regressed (worker-kernel-stack")
P("  journal 2026-12-19, Rank 4b v2); LLP16 leading-literal prefix: 15-cycle serial p_cur chain, regressed (v1)")
lit_ceiling = ms(LIT, LE16 - 2 * CHUNK)
P(f"  L1 ceiling (every literal visit packed, zero control): {lit_ceiling:.2f} ms")

P("L2 LONG control: remove the entry branch by deferring LONG copies to a per-page loop (S2), and sort them by length")
P("   class per page (S3). Gross = measured ordering term 20.5 cyc/long visit x modelled share of mispredicts removed [LABEL].")
r_ship = sum(t["pred_gshare12"].values()) / c8l
r_def = sum(t["pred_deferred_gshare12"].values()) / c8l
r_sort = sum(t["pred_sorted_gshare12"].values()) / c8l
P(f"  gshare12 mispredicts per long visit: shipped {r_ship:.3f} (i9 PMU 1.10; R4 counters 1.92 older build; callgrind 1.64), "
  f"deferred {r_def:.3f}, page-sorted {r_sort:.3f}; LONG/short transitions {t['long_transitions'] / c8l:.3f}/long")
ord_ms = LONG * PMU["ordering"] / GHZ / 1e6
for name, r in (("S2 deferred", r_def), ("S3 page-sorted", r_sort)):
    gross = ord_ms * (1 - r / r_ship)
    # the LONG code still passes the main loop once as a short code (16 B blind store, advance by its true length)
    main = ms(LONG, LE16)
    ovA = main + ms(m, 8 * CHUNK) + ms(LONG, REC16)              # branch-free 8 B record store every visit + read back
    ovB = main + ms(m / 16, OP) + ms(LONG, REC16 + 7.5 * OP)     # code-range bitmask pre-pass; re-walk <= 15 lengths
    srt = ms(LONG, 2 * OP) if "sorted" in name else 0.0
    netA, netB = gross - ovA - srt, gross - ovB - srt
    levers[f"L2 {name}"] = (max(netA, netB), None)
    P(f"  {name}: gross {gross:.2f} ms; overhead A (record store/visit) {ovA:.2f}, B (bitmask + re-walk) {ovB:.2f}, sort {srt:.2f} "
      f"-> net A {netA:+.2f}, B {netB:+.2f} ms")
P(f"  L2 ceiling (all ordering free, no overhead): {ord_ms:.2f} ms; frontier floor A already assumes "
  f"{PMU['long'] - (2.05 + F_LONGX * GHZ):.1f} cyc/long of it removed")
P("  realisation evidence (VM, reject-only): PB2-PB4 two-pass page-batched branchless dispatch incl. size-bucketed KILL")
P("  1.29-2.03x (dead-ends.tsv:226); uniform 64 B dispatch equal warm (long-visit-residual); LONG-to-end-of-page")
P("  ablation (wrong bytes, no bookkeeping) saved 0.42 of the visit on the VM.")
loc = LONG * PMU["local"] / GHZ / 1e6
P(f"L3 one-copy long words: already one dictionary copy per distinct word ({t['dict_entries']:,} entries for {c8l:,} long "
  f"visits = {c8l / t['dict_entries']:.2f}/entry; {t['dict_bytes'] / 8 / 1024:.1f} KiB/block; LRU reuse <= 32 KiB "
  f"{t['long_lru_hits_within_bytes']['32768'] / c8l:.3f}); register reuse: same code as previous LONG visit "
  f"{t['long_adjacent_same_code'] / c8l:.4f}, within last 4 {t['long_repeat_within_last_K_long']['4'] / c8l:.4f}. "
  f"Ceiling = measured locality term 1.58 cyc/long = {loc:.2f} ms: no lever")
P(f"RLE1 candidates (8 blocks): quartet starts {t['rle1_quartets']:,} ({t['rle1_quartets'] / t['n'] * 1e3:.3f} per kB), inside one word "
  f"{t['rle1_quartets_inside_word']:,}, spanning a seam {t['rle1_quartets_spanning_seam']:,}; frames {t['rle1_frames']}; seams with equal "
  f"bytes across {t['seams_equal_byte']:,} ({t['seams_equal_byte'] / c8m:.4f}/visit; literal|literal {t['seams_equal_byte_lit_lit']:,}); "
  f"visits with an interior quartet {t['visits_with_interior_quartet']:,} ({t['visits_with_interior_quartet'] / c8m:.5f}/visit)")
P("L4 settle algebra (word-level CRC terms on the deduplicated LONG dictionary): STOP at every price row (R2 check,")
P("   break-even 0.1019 ns/B > 0.095); CRC bytes N fixed. No lever.")
# L5 RLE1 by exception: per-byte work = CRC only; RLE1 found from seal-time word flags (interior quartet; prefix/suffix
# runs) + one test per seam (literal|literal seams 16 per vector compare on the u16 codes; other seams one table compare)
lit_lit = LIT - LIT_STREAKS_X1
other = m - 1 - lit_lit
exc = (t["rle1_quartets_spanning_seam"] + t["visits_with_interior_quartet"]) / c8m * m
eqseam = t["seams_equal_byte"] / c8m * m           # follow-up run-length check at equal-byte seams
l5_cost = ms(lit_lit, OP / 16) + ms(other, OP) + ms(eqseam, OP) + ms(exc, MISS + 64 * SETTLE["atlas"]) + ms(6_788_630, CHUNK)
P(f"L5 RLE1 by exception (8-block quartets {t['rle1_quartets'] / t['n'] * 1e3:.3f}/kB): seams lit|lit {lit_lit:,} x OP/16 + other "
  f"{other:,} x OP + equal-byte seams {eqseam:,.0f} x OP + exceptions {exc:,.0f} x (miss + 64 B rescan) + seal flags over distinct dictionary bytes 6.79M x chunk "
  f"= {l5_cost:.2f} ms; settle becomes crc10t {ms(N, SETTLE['crc10t']):.2f} + {l5_cost:.2f} = {ms(N, SETTLE['crc10t']) + l5_cost:.2f} ms "
  f"(a lever only against a fused settle above {(ms(N, SETTLE['crc10t']) + l5_cost) * 1e6 / N:.4f} ns/B: atlas row saves "
  f"{ms(N, SETTLE['atlas']) - ms(N, SETTLE['crc10t']) - l5_cost:.2f}, pf model {ms(N, SETTLE['pfmodel']) - ms(N, SETTLE['crc10t']) - l5_cost:+.2f}) "
  "[LABEL: Track P already removes RLE1 from the per-byte path via interval_rle::edited_length]")
L5_SETTLE = SETTLE["crc10t"] + l5_cost * 1e6 / N
best_lit = max(v[0] for k, v in levers.items() if k.startswith("L1"))
best_long = max(v[0] for k, v in levers.items() if k.startswith("L2"))
comb = best_lit + best_long
P(f"best central: L1 {best_lit:+.2f} + L2 {best_long:+.2f} = {comb:+.2f} ms ({cyc(comb * 1e6 / m):.3f} cyc/visit); "
  f"ceiling L1 + L2 + L3 = {lit_ceiling + ord_ms + loc:.2f} ms ({cyc((lit_ceiling + ord_ms + loc) * 1e6 / m):.3f} cyc/visit)")

# ---------------------------------------------------------------------------------------------------
P("\n== 4. decision: spell_settle per visit (cyc) vs the frontier budgets; gap in x1 ms (+ = over budget) ==")
P("| spelling basis | settle basis | today | today - levers (central) | T2 7.45 | T1 6.76 | T2 rest@floor 10.68 | T1 rest@floor 8.95 |")
P("|---|---|---:|---:|---:|---:|---:|---:|")
rows = {}
for sb, sp in (("H rows", spell_H + evac), ("PMU cycles", spell_PMU + evac)):
    for kb, kv in SETTLE.items():
        tot = sp + ms(N, kv)
        lev = tot - comb
        cells = []
        for bk in ("T2 uniform", "T1 uniform", "T2 rest-at-floors", "T1 rest-at-floors"):
            b = ms(m, BUD[bk])
            cells.append(f"{tot - b:+.2f} / {lev - b:+.2f}")
        rows[(sb, kb)] = (tot, lev)
        P(f"| {sb} | {kb} {kv:.4f} | {cyc(tot * 1e6 / m):.2f} ({tot:.2f} ms) | {cyc(lev * 1e6 / m):.2f} ({lev:.2f}) | "
          + " | ".join(cells) + " |")
P("cells: gap today / gap after central count levers, x1 ms; negative = inside the budget")
P(f"stale stage today {cyc(STALE):.2f} cyc ({ms(m, STALE):.2f} ms): gap to T2 {ms(m, STALE - BUD['T2 uniform']):.2f}, after central "
  f"levers {ms(m, STALE - BUD['T2 uniform']) - comb:.2f}; to T1 {ms(m, STALE - BUD['T1 uniform']):.2f} / {ms(m, STALE - BUD['T1 uniform']) - comb:.2f}")
# thresholds on the settle price
P("\nwith L5 applied where it lowers the settle (settle_eff = min(basis, crc10t + L5)) and L1 + L2 central:")
P("| spelling basis | settle basis | settle_eff ns/B | cyc/visit | T2 7.45 gap ms | T1 6.76 gap ms |")
P("|---|---|---:|---:|---:|---:|")
for sb, sp in (("H rows", spell_H + evac), ("PMU cycles", spell_PMU + evac)):
    for kb, kv in SETTLE.items():
        se = min(kv, L5_SETTLE)
        tot = sp + ms(N, se) - comb
        P(f"| {sb} | {kb} | {se:.4f} | {cyc(tot * 1e6 / m):.2f} | {tot - ms(m, BUD['T2 uniform']):+.2f} | {tot - ms(m, BUD['T1 uniform']):+.2f} |")
P("\nsettle price that meets each budget (ns/B), with spelling at H rows / PMU cycles, without / with central levers:")
for bk in ("T2 uniform", "T1 uniform", "T1 rest-at-floors"):
    b = ms(m, BUD[bk])
    th = [(b - (sp + evac) + d) * 1e6 / N for sp in (spell_H, spell_PMU) for d in (0.0, comb)]
    P(f"  {bk}: H {th[0]:.4f} / {th[1]:.4f}; PMU {th[2]:.4f} / {th[3]:.4f}   (floor {SETTLE['floor']:.4f}, crc10t 0.0608, "
      f"pf model {SETTLE['pfmodel']:.4f}, atlas 0.095)")
print("\n".join(out))
json.dump(dict(levers=levers, comb=comb, spell_H=spell_H, spell_PMU=spell_PMU, vw_bound_cyc=vw,
               rows={f"{a}|{b}": v for (a, b), v in rows.items()}), open(os.path.join(HERE, "price.json"), "w"), indent=1)
