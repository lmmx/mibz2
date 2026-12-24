#!/usr/bin/env python3
"""Checker's recharge of word-dag FT (x1 ms, par_fused 10T prices) with recounted counts and P9/P9.3/P10 realisation.

Prices: map/prices.md s4 rows (i9p:N cited), R2 check C2 (LONG mispredict counts), principal notes P9/P9.3/P10/P10.2
(VM-measured realisations; used as realised prices exactly as P9.3 instructs, and as reject checks).
Counts: exact x1 where the operation is R2's (strips, components, overlay, bands, LONG); FT counts pooled over the
inventor's 16 blocks + the checker's 16 fresh blocks (agg_check.json 'pooled32').  Budget: Strips->Bands pf 39.79
(prices.md s2; holes-output.txt:196); direct 42.67; 10 GB/s cap: none for this hole (prices.md s0, s2).
"""
import json

A = json.load(open("agg_check.json"))
P = {k: v["pooled32"] for k, v in A.items() if isinstance(v, dict)}
X = dict(strips=755021, comps=1299633, overlay=1843064, bands=827858, short=262001, long=106866,
         long_bytes=10244526, open_steps=2668970)
BUDGET, BAR, OPEN_STALE, OPEN_FLOOR = 39.79, 8.05, 47.84, 25.01
ns = dict(rx8=4.1, le16=0.52, rx4=2.9, hop_l2=3.91, le64=1.02, le32=0.72, mlp_l1=0.67, miss=3.65, crc=0.0624,
          byte=0.017, isect=7.4, ev=2.85)
# row citations: rx8/rx4 radix_pass_8b/4b i9p:5111-5118; le16 word_copy_le16 i9p:4975; hop_l2 rand_hop_l2_128k
# i9p:4912; le32/le64 word_copy_le32/64_avx2 i9p:4996-5004; mlp_l1 rand_hop_mlp_open_l1 i9p:4954; miss branch_miss
# i9p:5146; crc crc_pclmul s5; byte word_copy_chunk32_byte i9p:4989; isect interval_isect i9p:5089; ev P9.3 realised
# AVX2 interval-walk event (VM, 2x8 lanes, balanced 4-window).


def ms(c, p):
    return c * p / 1e6


ws, jm, lx, sp, so, ls, g16 = (P["walk_searches"], P["jumps"], P["lane_exits"], P["walk_splits"], P["split_overlaps"],
                               P["lane_starts"], P["span_gt16"])
fn = P["fn_strips"]
rows = []


def add(tag, name, v):
    rows.append((tag, name, v))
    return v


setup = sum([add("setup", "strips bucketed by byte 755,021 x 4.1", ms(X["strips"], ns["rx8"])),
             add("setup", "component records 1,299,633 x 0.52 [A5]", ms(X["comps"], ns["le16"])),
             add("setup", "overlay merge 1,843,064 x 2.9 [A2]", ms(X["overlay"], ns["rx4"])),
             add("setup", f"fn-chain precomposition {fn:,.0f} x (3.91 + 1.02) (+ visited-mark guard ~0)",
                 ms(fn, ns["hop_l2"] + ns["le64"]))])
walk_ev = add("walk", f"walk search events {ws:,.0f} x 2.85 [C1]", ms(ws, ns["ev"]))
lev = add("walk", f"16-ary levels {ws + g16:,.0f} x 0.67 [A3, V2 only]", ms(ws + g16, ns["mlp_l1"]))
lmis = add("walk", f"span > 16 mispredicts {g16:,.0f} x 3.65 [A4, V2 only]", ms(g16, ns["miss"]))
pushes = add("walk", f"chain-string pushes {jm:,.0f} x 0.72", ms(jm, ns["le32"]))
stores = add("walk", f"lane-stack byte stores {ws:,.0f} x 0.52", ms(ws, ns["le16"]))
exits_a4 = sum([add("walk", f"lane exit mispredicts {lx:,.0f} x 3.65 [A4]", ms(lx, ns["miss"])),
                add("walk", f"walk split mispredicts {sp:,.0f} x 3.65 [A4]", ms(sp, ns["miss"])),
                add("walk", f"refill pops {ls:,.0f} x 0.67", ms(ls, ns["mlp_l1"])),
                add("walk", f"split pushes {so - sp:,.0f} x 0.67", ms(so - sp, ns["mlp_l1"]))])
bands = add("bands", "band records + inline16 + LONG hash/probe/copy (R2's rows)",
            ms(X["bands"], ns["le16"]) + ms(X["short"], ns["le16"]) + ms(X["long_bytes"], ns["crc"]) +
            ms(X["long"], ns["mlp_l1"]) + ms(X["long_bytes"], ns["byte"]))
walk = walk_ev + lev + lmis + pushes + stores + exits_a4
V2 = setup + walk + bands
print("# Recount-based reproduction of the inventor's V2 (pooled 32 blocks)")
for tag, name, v in rows:
    print(f"  {tag:5s} {name:80s} {v:6.2f}")
print(f"  setup {setup:.2f} + walk {walk:.2f} + bands {bands:.2f} = V2 {V2:.2f}  (inventor 27.82 on its 16-block projection)")

print("\n# Corrections (each labelled; ms x1 pf)")
exits = lx + sp
corr = {}
corr["K1 drain: DFS-per-subtree lanes, 16 lanes, occupancy-weighted (x1.18; 1.08 at 8 lanes, 1.28 at 7.9 ns tail)"] = \
    (0.08 * walk_ev, 0.18 * walk_ev, 0.28 * walk_ev)
corr["K2 LONG mispredicts (R2-check C2: entry + hash-loop exit + dedup outcome 256,320; high + split loop exits)"] = \
    (ms(256320, ns["miss"]), ms(256320, ns["miss"]), ms(256320 + sp, ns["miss"]))
corr["K3 scalar exits at P10.2's measured band-start control 15-20 ns (VM) instead of A4 3.65 + pops"] = \
    (ms(exits, 15.0) - exits_a4, ms(exits, 17.5) - exits_a4, ms(exits, 20.0) - exits_a4)
corr["K4 AVX2 per-lane stores by extraction (P9.3: +11 ms stores/records for P8; P10.2: 5 ns/band VM)"] = (1.3, 1.95, 2.6)
corr["K5 V1 instead of V2 (A3 has no measured SIMD form; balancing 3-8 ms P9.3 est. replaces levels + span misp.)"] = \
    (3.0 - lev - lmis, 5.5 - lev - lmis, 8.0 - lev - lmis)
lo = V2 + sum(v[0] for v in corr.values())
mid = V2 + sum(v[1] for v in corr.values())
hi = V2 + sum(v[2] for v in corr.values())
for k, v in corr.items():
    print(f"  {k:112s} {v[0]:+6.2f} {v[1]:+6.2f} {v[2]:+6.2f}")
print(f"\n  corrected FT body: low {lo:.2f}  central {mid:.2f}  high {hi:.2f}  ms x1 pf")
for name, b in [("low", lo), ("central", mid), ("high", hi)]:
    print(f"   {name:7s}: margin vs 39.79 = {BUDGET - b:+6.2f} ms ({(BUDGET - b) / BAR:+.2f} bar beyond the first); "
          f"saving vs stale Open 47.84 = {OPEN_STALE - b:5.2f} ms = {(OPEN_STALE - b) / BAR:.2f} bars; vs Open floors 25.01: {OPEN_FLOOR - b:+.2f}")
a2 = ms(X["overlay"], ns["isect"]) - ms(X["overlay"], ns["rx4"])
print(f"  A2 fails (overlay at interval_isect 7.4, i9p:5089): +{a2:.2f} -> central {mid + a2:.2f} (over budget)")
sc = ms(ws, 7.9) - walk_ev
print(f"  scalar events at P9 floor2 7.9 ns instead of C1 2.85 (no drain factor): central {mid - corr[list(corr)[0]][1] + sc:.2f}")
be = (BUDGET - (mid - walk_ev * 1.18)) / (ws * 1.18) * 1e6
print(f"  break-even C1 price at the corrected central (drain included): {be:.2f} ns/event (P9.3 measured 2.82-2.88)")

print("\n# VM-shaped reject check (principal P9.3/P10 method; VM ms x1; Open's replaced share ~55 ms VM, 48-70)")
vm = dict(pieces_table=(9.0, 9.0), balancing=(3.5, 8.2), precomposition=(3.0, 4.0), step0_overlay=(5.0, 8.0),
          walk_events=(ms(ws, 2.85) * 1.08, ms(ws, 2.85) * 1.28), stores=(2.2, 3.5),
          scalar_exits=(ms(exits, 15.0), ms(exits, 24.0)), bands_words=(4.1, 4.1), long_misp=(0.9, 1.3))
vlo = sum(v[0] for v in vm.values())
vhi = sum(v[1] for v in vm.values())
for k, v in vm.items():
    print(f"  {k:16s} {v[0]:6.2f} - {v[1]:6.2f}")
print(f"  FT VM-shaped {vlo:.1f} - {vhi:.1f} ms (central {(vlo + vhi) / 2:.1f}) vs Open ~55: ratio "
      f"{vlo / 55:.2f} - {vhi / 55:.2f}; in C0 units (Open replaced = 0.549 C0): {vlo / 55 * 0.549:.3f} - {vhi / 55 * 0.549:.3f}"
      f" (inventor's kill line 0.457)")
json.dump(dict(V2_recount=V2, corrected=[lo, mid, hi], a2_fail_central=mid + a2, vm=[vlo, vhi],
               breakeven_C1=be), open("price_check.json", "w"), indent=1)
