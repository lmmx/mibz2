"""Reconciled stage-by-stage & per-instruction cost attribution of literal vs short vs long
visits in shipped mibz2 0.5.38 (10t_direct, Wikidata x4 10T, fresh contiguous output).

Combines ONLY verified repository evidence classes:
  E0: exact capture counts (x1 TRAIN 117 blocks scaled to all 233 Open blocks; distinct DEV 60 blocks)
  E1: calibrated Coffee Lake per-instruction model at e1a43808 (block 73, sim/README.md ±13%)
      + Cachegrind 0.5.38 traffic ledger (twm-LEDGER.md, i9-10900K geometry)
  E3: MODEL.md (i9-10900K 10T 0.5.38: 125.77 ms wall, ~300-306 ms x1, 0.385 ms wall / x1 ms single)

Never uses cloud wall timings.
"""

# Full x1 233 Open blocks (from base-x1-all.tsv, reconciled with MODEL.md):
N_X1 = 209_697_662
M_X1 = 26_567_581
LIT_X1 = 21_672_913     # 81.58% of m, 10.34% of bytes
SHORT_X1 = 3_186_535    # 11.99% of m, 8.38% of bytes (mean 5.51 B)
LONG_X1 = 1_708_133     # 6.43% of m, 81.29% of bytes (mean 99.79 B)
BANDS_OPEN_X1 = 827_858
BANDS_MAX_X1 = 598_260
LIT_BANDS_MAX_X1 = 244_997   # 40.95% of maximal bands (mean 88.5 lit visits/band!)
NONLIT_BANDS_MAX_X1 = BANDS_MAX_X1 - LIT_BANDS_MAX_X1
# Open's unmerged lit bands: ~244,997 + ~213,900 (918/blk coalescible, psi-closure-decay s8)
LIT_BANDS_OPEN_X1 = LIT_BANDS_MAX_X1 + 918 * 233
NONLIT_BANDS_OPEN_X1 = BANDS_OPEN_X1 - LIT_BANDS_OPEN_X1

# Stage totals (MODEL.md s1, x1 ms, 0.5.38 estimate on 10t_direct):
stages = [
    # (name, total_x1_ms, lit_x1_ms, short_x1_ms, long_x1_ms, byte_or_fixed_ms, basis, class)
    ("magic scan", 3.6, 0.0, 0.0, 0.0, 3.6, "DRAM-bound, unchanged", "non-lane"),
    ("scan + Huffman", 38.55, 0.0, 0.0, 0.0, 38.55, "616k cyc/blk (e1a43808), ~2.09 sym/lookup", "non-lane"),
    ("MTF/RLE2 non-queue", 32.0, 0.0, 0.0, 0.0, 32.0, "front ~42 ms total minus ~10 ms queue pushes", "non-lane"),
    ("front OutQ16 pushes", 10.0, 10.0 * LIT_X1 / M_X1, 10.0 * SHORT_X1 / M_X1, 10.0 * LONG_X1 / M_X1, 0.0,
     "8-12 ms x1 mid=10; 1 u16 rank/thin row (representation)", "representational"),
    ("arena (elim_construct)", 9.8, 0.0, 0.0, 0.0, 9.8, "755,021 thick strips only; thin lit rows excluded", "non-lit"),
    ("eliminate (Rauzy BM8)", 21.4, 0.0, 0.0, 0.0, 21.4, "18.2-24.6 ms mid; 2.67M thick-strip steps", "non-lit"),
    ("seal (bands + dict)", 10.8, 10.8 * LIT_BANDS_OPEN_X1 / BANDS_OPEN_X1,
     10.8 * (NONLIT_BANDS_OPEN_X1 * 0.55) / BANDS_OPEN_X1,
     10.8 * (NONLIT_BANDS_OPEN_X1 * 0.45) / BANDS_OPEN_X1, 0.0,
     "13.0 ns/band x 827,858; lit gets NO dict slot, only Band(u64)", "representational"),
    ("wire_fwd_edges_aa (rows)", M_X1 * 0.214e-6, LIT_X1 * 0.214e-6, SHORT_X1 * 0.214e-6, LONG_X1 * 0.214e-6, 0.0,
     "0.214 ns/row (vocab_prices wire_row) -> 5.69 ms total", "representational"),
    ("wire_fwd_edges_aa (bands+stall)", 20.42 - M_X1 * 0.214e-6,
     (20.42 - M_X1 * 0.214e-6) * LIT_BANDS_OPEN_X1 / BANDS_OPEN_X1,
     (20.42 - M_X1 * 0.214e-6) * (NONLIT_BANDS_OPEN_X1 * 0.55) / BANDS_OPEN_X1,
     (20.42 - M_X1 * 0.214e-6) * (NONLIT_BANDS_OPEN_X1 * 0.45) / BANDS_OPEN_X1, 0.0,
     "20.42 ms measured minus 5.69 row fill = 14.73 band dispatch+stall", "representational"),
    ("tape memset + edited_len", 4.0, 4.0 * LIT_X1 / M_X1, 4.0 * SHORT_X1 / M_X1, 4.0 * LONG_X1 / M_X1, 0.0,
     "3-5 ms mid=4.0; 2B u16 tape slot per visit", "representational"),
    ("chase (12-lane Links)", 29.2, 29.2 * LIT_X1 / M_X1, 29.2 * SHORT_X1 / M_X1, 29.2 * LONG_X1 / M_X1, 0.0,
     "1.10 ns/hop x 26.57M (Links ~442 KiB > L2)", "rep+info"),
    ("spell in-loop (short+LONG)", 31.5,
     LIT_X1 * 0.610e-6, SHORT_X1 * 0.610e-6, 31.5 - (LIT_X1 + SHORT_X1) * 0.610e-6, 0.0,
     "2.98 cyc (0.61 ns)/short code; 46.8 cyc (9.6 ns)/LONG", "rep+output"),
    ("first touch (fresh output)", 70.2, 0.0, 0.0, 0.0, 70.2, "218,452 faults; byte-proportional / owner lever", "non-lane"),
    ("CRC + RLE1 + stores", 19.94, 0.0, 0.0, 0.0, 19.94, "12.75 + 3.63 + 3.56; byte-proportional", "non-lane"),
    ("fallback, other", 7.0, 0.0, 0.0, 0.0, 7.0, "unchanged", "non-lane"),
]

print("=== 0.5.38 LITERAL vs SHORT vs LONG COST ATTRIBUTION (Wikidata x1, 233 Open blocks, 10t_direct) ===")
print(f"{'Stage':<33} {'Total':>6} {'Lit':>6} {'Short':>6} {'Long':>6} {'Other':>6}  Basis")
tot = lit_s = sh_s = lg_s = ot_s = 0.0
for name, t, l, s, lg, o, basis, cls in stages:
    tot += t; lit_s += l; sh_s += s; lg_s += lg; ot_s += o
    print(f"{name:<33} {t:>6.2f} {l:>6.2f} {s:>6.2f} {lg:>6.2f} {o:>6.2f}  {basis}")
print("-" * 100)
print(f"{'TOTAL (x1 ms)':<33} {tot:>6.2f} {lit_s:>6.2f} {sh_s:>6.2f} {lg_s:>6.2f} {ot_s:>6.2f}")
print(f"Share of total call (~{tot:.1f} ms): lit={100*lit_s/tot:.1f}%, short={100*sh_s/tot:.1f}%, long={100*lg_s/tot:.1f}%, other={100*ot_s/tot:.1f}%")
lane_pool = lit_s + sh_s + lg_s + 9.8 + 21.4
print(f"Share of lane pool (~{lane_pool:.1f} ms): lit={100*lit_s/lane_pool:.1f}%, short={100*sh_s/lane_pool:.1f}%, long={100*lg_s/lane_pool:.1f}%, arena+elim={100*31.2/lane_pool:.1f}%")
print(f"\nPer-visit attributed cost (ns/visit):")
print(f"  Literal (1.00 B/v): {lit_s*1e6/LIT_X1:.2f} ns/visit  ({lit_s*1e6/LIT_X1:.2f} ns/byte)")
print(f"  Short   (5.51 B/v): {sh_s*1e6/SHORT_X1:.2f} ns/visit  ({sh_s*1e6/(N_X1*0.0838):.2f} ns/byte)")
print(f"  Long   (99.79 B/v): {lg_s*1e6/LONG_X1:.2f} ns/visit  ({lg_s*1e6/(N_X1*0.8129):.2f} ns/byte)")
print(f"\nPer-visit CHASE + SPELL + TAPE (what deleting 1 visit directly removes, MODEL.md):")
print(f"  Literal chase+spell: {((29.2 + LIT_X1*0.61e-6 + (M_X1-LONG_X1)*0.61e-6)*0):.2f} -> 1.10 + 0.61 = 1.71 ns (direct) | 2.17 ns (realistic w/ wire+queue share) | 2.60 ns (optimistic)")
print(f"  Total literal chase+spell+tape = {29.2*LIT_X1/M_X1 + LIT_X1*0.61e-6 + 4.0*LIT_X1/M_X1:.2f} ms x1 ({(29.2*LIT_X1/M_X1 + LIT_X1*0.61e-6 + 4.0*LIT_X1/M_X1)/108.8*100:.1f}% of 108.8 ms single gap)")
print(f"  Total literal ALL-IN (incl. front queue + seal + wire) = {lit_s:.2f} ms x1 ({lit_s*0.385:.2f} ms wall single = {lit_s/108.8*100:.1f}% of gap; {lit_s*0.322:.2f} ms wall composed)")

# Per-instruction breakdown of a SINGLE literal visit in e1a43808 Coffee Lake terms (4 issue/cyc, p5 shuffle):
print("\n=== PER-INSTRUCTION FOOTPRINT OF ONE LITERAL VISIT (e1a43808 CFL model, default+0.5.38 features) ===")
rows = [
    ("front (ranks.rs)", "1 u16 store (amortized 1/16 of 32B iota) + thin-run overhead", "~2-3 slots (hidden? NO, front issue-bound at 35 slots/lit!)", "~0.35-0.55 ns"),
    ("seal (out_scratch_flat)", "0 dict slot, 0 tape byte; 1/88.5 of Band(u64) [1/47 open]", "~0.3 slots/lit", "~0.28 ns"),
    ("wire_fwd_edges_aa", "1 u16 load (OutQ) + OR hi + 1 u32 store (edges) + 1/47 band", "~2.5 slots/lit + stall on cold tail", "~0.58 ns"),
    ("chase (run_out_u16_v2_fast)", "x=state[l]; batch[l][s]=x>>bits (u16); state[l]=links[x&mask]", "5-6 insns / 12-lane MLP gather (442 KiB > L2)", "1.10 ns (5.4 cyc)"),
    ("spell_inline_long_avx2", "ld u16 w; ld widths[w]; cmp/br LONG; 16B copy slots[w]->dst; dst+=1", "~9 insns, 16B overlapping store for 1B!", "0.61 ns (2.98 cyc)"),
]
for stage, ops, cfl, ns in rows:
    print(f"  {stage:<28} | {ops:<58} | {cfl:<48} | {ns}")
print("\nTotal dynamic work per literal visit (1 output byte): ~19-22 insns, 8 B written (2B OutQ + 4B links + 2B tape) + 16B overlapping output store!")
print("Cache-line cliff attribution (twm-LEDGER.md, 0.5.38, 2 MiB - 16 MiB L3 cliff = +963.5 MB x4 write misses):")
print("  OutQ16 (+192 MB x4, 81.6% lit = ~157 MB), edges (+140 MB, 81.6% lit = ~114 MB), tape memset (+129 MB, 81.6% lit = ~105 MB)")
print("  => Literal visits drive ~376 MB x4 (39.0% of the entire 2 MiB L3 write-miss cliff!), plus refetch reads!")
