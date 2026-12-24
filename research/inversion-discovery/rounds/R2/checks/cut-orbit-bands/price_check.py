#!/usr/bin/env python3
"""Checker's re-pricing of the cut-orbit tower (x1 pf; prices.md rows; counts = candidate totals, re-added and
confirmed per block by recount.py on 15 blocks; lane drain from recount*.jsonl).

Tier B (candidate)      reproduced from all233-totals.json and price.py's rows.
C1 jump hops vs A4      A4 makes every floor uniform: (tot, clen, N) of a strip are fields of its packed 16 B
                        component record (fits: start u32, tot i32, first(N) u16, span(N) u16, clen u8, string
                        offset u16, type u8), so a chain jump is NOT a separate dependent load: -J x 1.33.
                        (With a separate chain table, A4 needs a chain hop on EVERY floor overlap of a search
                        piece: S_nonroot, not J: +(S_nonroot - J) x 1.33.)
C2 extra mispredicts    data-dependent exits outside A4's three: LONG entry, LONG hash-loop exit, dedup hit/miss,
                        DFS root boundary (0 .. 0.5 per root); branch_miss 3.65 (i9p:5146).
C3 lane drain           8 contiguous equal-count root ranges, interleaved rounds at max(3.91, k x 1.33) ns
                        (rand_hop_l2_128k i9p:4912 / rand_hop_mlp_open_l2 i9p:4961): event-weighted factor from 15 blocks.
C4 event body           root/search events at the elimination step's own body floor, 13 cycles (prices.md s3 floor
                        basis "elimination llvm-mca 13 + ~13 mispredict = 26 cyc", 10T clock 4.881 GHz -> 2.66 ns),
                        instead of a bare 8-lane gather (1.33 ns ~ 6.5 cycles, a ~5-uop loop body). CONDITIONAL.
"""
import glob
import json

t = json.load(open('/home/user/mibz2/research/inversion-discovery/rounds/R2/cut-orbit-bands/all233-totals.json'))
ms = lambda c, ns: c * ns / 1e6
P = dict(mlp_l2=1.33, mlp_l1=0.67, hop_l2=3.91, miss=3.65, rdx4=2.9, rdx8=4.1, le16=0.52, le64=1.02, chunkB=0.017,
         crcB=0.0624, ghz10=4.881, v6=4.5)
S, Cc, G, B = t['n_strips'], t['n_comp'], t['n_roots'], t['bands']
Sn = t['searches'] - G
J = t['jumps']
E = G + Sn + J
RS = G + Sn  # root/search events (each also processes its overlaps: floors incl. jumps, bands)
overlay = t['strip_span_sum'] + t['root_overlaps']
extra = t['overlaps_multi'] - t['multi']
# ---- candidate Tier B (reproduce)
setup = ms(S, P['rdx8']) + ms(Cc, P['le16']) + ms(overlay, P['rdx4']) + ms(t['strips_nested'], P['hop_l2']) + ms(t['strips_nested'], P['le64'])
mis_c = B + t['multi'] + t['search_span_gt16']
walk = ms(E, P['mlp_l2']) + ms(J, P['le16']) + ms(t['search_log16_sum'], P['mlp_l1']) + ms(extra, P['mlp_l1']) + ms(mis_c, P['miss'])
bands = ms(B, P['le16']) + ms(t['bands_short'], P['le16']) + ms(t['band_word_bytes_long'], P['crcB']) + ms(t['bands_long'], P['mlp_l1']) + ms(t['band_word_bytes_long'], P['chunkB'])
TB = setup + walk + bands
print(f'Tier B reproduced: setup {setup:.2f} + walk {walk:.2f} + bands {bands:.2f} = {TB:.2f} ms (candidate 33.86)')
# ---- C1
# uniform A4: every floor overlap of a search piece also writes its chain string (1 B if not nested): Sn copies, not J
c1_copies = ms(Sn - J, P['le16'])
c1_fused = -ms(J, P['mlp_l2']) + c1_copies
c1_sep = ms(Sn - J, P['mlp_l2']) + c1_copies
print(f'C1 jump hops under A4: fused records {c1_fused:+.2f}; separate chain table {c1_sep:+.2f} (A4 needs {Sn:,} chain hops and string writes, not {J:,}; string writes {c1_copies:+.2f} included)')
# ---- C2
long_b = t['bands_long']
dedup_hits = t['bands_long'] - t['distinct_long_words']
c2_lo_n = long_b + long_b + min(dedup_hits, t['distinct_long_words'])
c2_lo = ms(c2_lo_n, P['miss'])
# upper range: DFS root boundary (<= 0.5 per root if not made branchless), overlap-loop exits of pieces with >= 3 overlaps
# (<= extra children - multi), third 16-ary level exits: lvl16 = (Sn - span1) + gt16 + gt256 (max span 707 < 4096);
# span1 share 1.0% of searches measured on 6 blocks (recount6b.jsonl)
ge3 = extra - t['multi']
span1 = 0.010 * Sn
gt256 = t['search_log16_sum'] - (Sn - span1) - t['search_span_gt16']
c2_hi_n = c2_lo_n + 0.5 * G + ge3 + gt256
c2_hi = ms(c2_hi_n, P['miss'])
print(f'C2 extra mispredicts: LONG entry {long_b:,} + LONG loop exit {long_b:,} + dedup outcome {min(dedup_hits, t["distinct_long_words"]):,} = {c2_lo_n:,}'
      f' (+ root boundaries <= {int(0.5 * G):,} + >=3-overlap exits <= {ge3:,} + third-level exits ~{int(gt256):,}): {c2_lo:+.2f} .. {c2_hi:+.2f}')
# ---- C3 lane drain (my recount, 15 blocks)
rows = [json.loads(l) for f in ('recount47.jsonl', 'recount14.jsonl') for l in open(f)]
num = sum(r['lane8_sched_ns'] for r in rows)
den = sum(r['lane8_ideal_ns'] for r in rows)
fac = num / den
c3 = ms(RS, P['mlp_l2']) * (fac - 1)
print(f'C3 lane drain: event-weighted 8-lane factor {fac:.4f} on 15 blocks (per block {min(r["lane8_sched_ns"] / r["lane8_ideal_ns"] for r in rows):.3f}'
      f'..{max(r["lane8_sched_ns"] / r["lane8_ideal_ns"] for r in rows):.3f}) on the root/search hop term: {c3:+.2f}')
TBs_lo = TB + c1_fused + c2_lo + c3
TBs_hi = TB + c1_fused + c2_hi + c3
TBsep_lo = TB + c1_sep + c2_lo + c3
TBsep_hi = TB + c1_sep + c2_hi + c3
print(f'Tier B corrected at sheet prices (bare-gather event): fused {TBs_lo:.2f}..{TBs_hi:.2f}; separate chain table {TBsep_lo:.2f}..{TBsep_hi:.2f}')
# ---- C4 event body at 13 cycles
cyc = 1 / P['ghz10']
body13 = 13 * cyc
c4 = ms(RS, body13 - P['mlp_l2'])
TB2_lo, TB2_hi = TBs_lo + c4, TBs_hi + c4
print(f'C4 event body: {RS:,} root/search events at 13 cyc = {body13:.3f} ns instead of 1.33: {c4:+.2f}')
print(f'Tier B** (fused, floor-level body): {TB2_lo:.2f} .. {TB2_hi:.2f} ms; mid {(TB2_lo + TB2_hi) / 2:.2f}; vs pf 39.79 margin {39.79 - TB2_hi:.2f}..{39.79 - TB2_lo:.2f}; vs direct 42.67 margin {42.67 - TB2_hi:.2f}..{42.67 - TB2_lo:.2f}')
per_cyc = ms(RS, cyc)
be = 13 + (39.79 - (TB2_lo + TB2_hi) / 2) / per_cyc
print(f'Sensitivity: +1 cycle per root/search event = +{per_cyc:.2f} ms; pf budget breaks above {be:.1f} cycles of non-mispredict body per root/search event')
# all-in non-mispredict cycles per root/search event: candidate (A4 fused equivalent), C4 central, break-even
nm_cand = (ms(RS, P['mlp_l2']) + ms(t['search_log16_sum'], P['mlp_l1']) + ms(Sn, P['le16']) + ms(extra, P['mlp_l1'])) / per_cyc
nm_c4 = nm_cand + c4 / per_cyc
mis_lo, mis_hi = ms(mis_c, P['miss']) + c2_lo, ms(mis_c, P['miss']) + c2_hi
be_nm_lo = (39.79 - setup - bands - mis_hi - c3) / per_cyc
be_nm_hi = (39.79 - setup - bands - mis_lo - c3) / per_cyc
print(f'Non-mispredict cycles per root/search event: candidate charges (fused A4) {nm_cand:.1f}; C4 central {nm_c4:.1f}; pf break-even {be_nm_lo:.1f}..{be_nm_hi:.1f}')
# checker's uop estimate for one search event (state spill 12, 16-ary level 7, record 6, overlap 8, select/emit/child 10, string push 3, loop 3)
for U, ipc in ((50, 4.0), (50, 3.0), (50, 2.4), (50, 2.0), (60, 3.0)):
    lo = setup + bands + mis_lo + c3 + ms(RS, U / ipc * cyc)
    hi = setup + bands + mis_hi + c3 + ms(RS, U / ipc * cyc)
    print(f'  {U} uops per root/search event at IPC {ipc} ({U / ipc:.1f} cyc, all non-mispredict walk work): Tier B {lo:.2f} .. {hi:.2f} ms')
# measured L2 elimination step (v6, excl. put, incl. its own case mispredicts) per root/search event, band-end mispredicts dropped
v6 = TBs_lo - c3 + ms(RS, P['v6'] - P['mlp_l2']) - ms(B, P['miss'])
v6h = TBs_hi - c3 + ms(RS, P['v6'] - P['mlp_l2']) - ms(B, P['miss'])
print(f'Variant: root/search event = one measured L2 elimination step elim_step_l2_v6 10T 4.5 ns (i9p:5019, H), band-end mispredicts dropped: {v6:.2f} .. {v6h:.2f} ms')
# allowance
allow = 39.79 - setup - bands
print(f'Walk allowance {allow:.2f} ms = {allow * 1e6 / RS:.2f} ns = {allow * 1e6 / RS * P["ghz10"]:.1f} cycles per root/search event all-in')
# like-for-like with Open at floors
open_floor = ms(S, 7.79) + ms(t['costmap_steps'], 5.33) + ms(B, 5.92)
print(f'Open replaced span at its floors (strips 7.79, steps 5.33, bands 5.92): {open_floor:.2f} ms; tower Tier B** loses by {(TB2_lo + TB2_hi) / 2 - open_floor:.2f}')
print(f'Counts: E {E:,} root/search {RS:,} jumps {J:,} overlay {overlay:,} mispredicts(cand) {mis_c:,}; RS/Open steps {RS / t["costmap_steps"]:.3f}')
