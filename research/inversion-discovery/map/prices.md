# Map part "prices": primitive price sheet and pricing recipe (final, 2026-12-24)

Pins: master 9792490c (work branch d71cf65e = master + R0; no diff in any cited path). Cost map 0.5.35
profile (`CostPlanner(release="0.5.35")`, tag de62367f). Files (blob at 9792490c): `CM/results/i9-prices.json`
f0499a15, `i9-floors.json` e7287b30, `release-prices.json` af0ded39, `primitive-catalogue.json` 0c73d3fd,
`CM/price-provenance.json` ecc21c3f, `CM/plan.py` 1e51dd13 (CM = research/cost-map). Hole pricer: branch
claude/exciting-shannon-0vsbqx e7c6cb45 `research/explorations/synth-operation-holes/holes.py`; its output
`results/holes.json` (sha256 e99e340b...) is copied to `map/prices/holes.json`. Helpers here:
`map/prices/stage_table.py` (+.out: per-route stage table), `map/prices/price_body.py` (+.out: body pricer,
self-check, worked example, 10 GB/s caps). Lines `i9p:N` = i9-prices.json line, `i9f:N` = i9-floors.json line.

## 0. Decision facts
- Whole inversion Runs->Output, par_fused: bar budget **180.85 ms x1** = 0.862 ns/BWT row (n) = 6.81 ns/visit (m)
  = 11.94 ns/maximal L-run (r) = 11.08 ns/MTF record. **10 GB/s cap 119.16 ms** = 0.568 ns/row = 7.87 ns/r.
  Direct: bar 260.99 but 10 GB/s cap 90.72 (cap includes its 41.34 ms first-touch floor).
- 10 GB/s from par_fused needs **69.74 ms x1 net CPU saving** (58.29 before the 0.1641 overlap haircut); from
  direct 180.85. On pf, Tour->Output and Strips->Bands cannot reach 10 GB/s even at zero cost; Links->Output cap 28.92.
- Per-n-row work kills: full LF/psi table 2.15 ns/row 1T = 451 ms x1; sequential plain walk 0.35 ns/row = 73 ms.
- Output floors: CRC 10.09 (0.0481 ns/B), stores 3.56 (0.017 ns/B), fused RLE1+CRC settle 14.50 (0.24 x
  spell_settle), first touch 41.34 (direct only, 807 ns/4 KiB page). Bandwidth (wall, not CPU): fresh streaming
  write of the x4 output 52.0 ms at 0.062 ns/B (research/explorations/decoder-floor/README.md:195-202), under the 83.88 ms target.
- Open's marginal visit (par_fused) = 3.38 ns (chase 1.43 + spell 1.73 + wire 0.22); MLP hop L3 4.45 ns,
  mispredict 3.65 ns (10T). VM (this container) can only reject: its 2 MiB L2 flatters 256 KiB-2 MiB kernels.

## 1. Conversion constants (x1 = Wikidata x1, 233 Open blocks; i9p:2 counts_x1; BRIEF for r)
| count | x1 | | count | x1 |
|---|---:|---|---|---:|
| n (rows = pre-RLE1 bytes) | 209,697,662 | | strips (thick runs > 16) | 755,021 |
| out_bytes (post-RLE1) | 209,691,304 | | bands | 827,858 |
| r maximal L runs | 15,141,602 | | steps (elimination) | 2,668,970 |
| MTF run records (holes "runs") | 16,320,934 | | long_spells (> 16 B) | 1,707,792 |
| huff_syms | 24,970,771 | | puts / put_bytes | 1,647,746 / 32,908,218 |
| m retained rows (visits) | 26,567,581 | | pieces / thin_runs (bulk-op vm-bench) | 15,141,615 / 14,386,594 |
| pages (n/4096) | 51,196 | | init/final nodes | 1,802,974 / 816,102 |
Planner units `*_all` cover all 431 blocks (huff_syms_all 24,978,868, mtf_runs_all 16,326,954, out_bytes_all
209,700,196). **x1 ms = count_x1 x ns / 1e6.** Cost-map stage ms are x4 (`base_ms/4` = x1, holes.py:125).
Wall: par_fused wall_x4 = cpu_x4/10 x 0.998 (plan.py:777, tail factor measured), so 1 ms x1 CPU = 0.3992 ms
x4 wall; direct eff 1.0407 -> 0.4163. Baseline walls x4: par_fused 107.15 (7.83 GB/s), direct 146.81, stream
149.07 (scanner-bound), 1T 1075.2. Target 83.88 ms x4 (i9f:74). Composition overlap: when >= 2 top-level stages
change, wall saving x (1 - 0.1641) (plan.py:51; holes.py budgets do NOT apply it).

## 2. Budgets (holes.json; bar = 3% of route: pf 8.05, direct 10.58) and 10 GB/s caps (price_body.out)
| hole (reads -> writes) | replaced pf | bar budget pf | 10 GB/s cap pf | replaced di | bar budget di | cap di |
|---|---:|---:|---:|---:|---:|---:|
| Runs -> Output | 188.90 | 180.85 | 119.16 | 271.57 | 260.99 | 90.72 |
| ThinQ+Strips -> Output | 155.49 | 147.44 | 85.76 | 237.04 | 226.46 | 56.19 |
| ThinQ+Bands -> Output | 107.65 | 99.60 | 37.91 | 183.78 | 173.20 | 2.94 |
| Links -> Output | 98.66 | 90.61 | 28.92 | 170.47 | 159.89 | none |
| Runs -> Tour | 128.32 | 120.27 | 58.58 | 143.74 | 133.16 | none |
| Runs -> Links | 90.24 | 82.19 | 20.51 | 101.10 | 90.52 | none |
| Tour -> Output | 60.58 | 52.53 | none | 127.83 | 117.25 | none |
| Strips -> Bands | 47.84 | 39.79 | none | 53.25 | 42.67 | none |
Budget = sum of replaced stage ms x1 - bar (self-checked in price_body.py). Caps = largest body ms x1 whose
plan.py wall (replaced stages zeroed, body as extra ms, overlap applied) is <= 83.88 ms x4. Other holes: 234 in
holes.json (198 possible); `possible` = no two small blocks agree on the reads and differ on the writes.

## 3. Route stage tables (0.5.35; stage_table.out) and i9 floors (i9f:80-264, 0.5.33-era prices)
| stage | unit | pf ns | pf x1 ms | direct ns | di x1 ms | 1T ns | 1T x1 ms | floor ns 1T/10T | status |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| magic_scan | out_byte | 0.0289 | 6.05 | 0.0285 | 5.98 | - | - | | stale |
| huffman_scan | huff_sym | 1.395 | 34.84 | 1.425 | 35.60 | 1.270 | 31.73 | 0.855/0.927 | current |
| mtf_rle2 | mtf_run | 1.977 | 32.27 | 1.993 | 32.54 | 1.683 | 27.48 | 1.269/1.377 | current |
| pass1 | mtf_run | 2.046 | 33.41 | 2.115 | 34.53 | 1.817 | 29.67 | 0.982/1.065 | stale |
| elim_construct | strip | 11.69 | 8.82 | 13.01 | 9.82 | 10.34 | 7.80 | 7.18/7.79 | stale |
| elimination | step | 11.00 | 29.35 | 12.24 | 32.67 | 9.73 | 25.96 | 4.91/5.33 | stale |
| elim_seal | band | 11.68 | 9.67 | 13.00 | 10.77 | 10.34 | 8.56 | 5.46/5.92 | stale |
| wiring | m (w: bands .35/.23) | 0.338 | 8.99 | 0.501 | 13.31 | 0.253 | 6.73 | 0.198/0.215 | provisional |
| chase_or_walk | m | 1.433 | 38.07 | 1.605 | 42.64 | 1.251 | 33.24 | 0.512/0.933 | stale |
| spell_settle (pf) / spelling | m | 2.275 | 60.43 | 4.195 | 111.45 | 1.418 | 37.67 | 1.092/1.184 (bundle) | stale |
| rle1 / crc (separate) | out_byte | ~0 | 0.16 | 0.0173/0.0608 | 3.63/12.75 | 0.2274/0.0481 | 47.68/10.09 | | current |
| other_overhead+fallback | out_byte | 0.030 | 6.35 | 0.033 | 6.98 | 0.0105 | 2.21 | | stale |
| **route total** | | | **268.42** | | **352.68** | | **268.81** | | |
Count weights (plan.py:264-334): spell_settle pf = 0.24 out_bytes + 0.267 long_spells + 0.493 m (long visit
8.685 ns 1T measured #3877, 9.43 ns 10T clock-scaled; release-prices.json:43); spelling direct = 0.371 out_bytes
(first touch) + 0.145 long + 0.485 m; wiring band_ns 3.76 (provisional VM, range 3.5-8.06). Floors: i9f basis
strings (hard/plausible cycles): chase port-6 2.71 cyc/row; elimination llvm-mca 13 + ~13 mispredict = 26 cyc;
spell_settle 3.78-5.78 cyc/row incl. settle-crc p5 floor 14 cyc/64 B. Stale = shipped kernel postdates the
measurement (price-provenance.json); a stale price ranks ideas, it does not size a saving.

## 4. i9 primitive prices (atlas_primitives, i9p:4873-5241; ns per unit, 1T / 10T; conf. H/M)
| class | primitive (unit) | 1T | 10T | src |
|---|---|---:|---:|---|
| dependent chase | rand_hop_l1_32k (1 lane, <= 32 KiB) | 0.944 | 1.024 | i9p:4905 M |
| | rand_hop_l2_128k | 2.27 | 3.91 | i9p:4912 H |
| | rand_hop_l3_1m / 2m / 4m | 10.32/11.02/11.34 | 21.27/24.55/33.5 | i9p:4919-4933 H |
| | rand_hop_dram_64m; 4-lane DRAM line chase | 78.71; 21.55 | 87.83; 46.55 | i9p:4940,4947 H |
| | Open serial chase per row (chase_serial) | 2.99 | 5.60 | i9f:59 |
| | l3_curve 1 MiB by threads 1/2/4/6/8/10 | 10.32/10.67/11.15/12.11/12.79/21.27 | | i9f:6 |
| MLP gather | rand_hop_mlp_open_l1 (Open 8-lane interleaved) | 0.60 | 0.67 | i9p:4954 H |
| | rand_hop_mlp_open_l2 (32-256 KiB) | 1.15 | 1.33 | i9p:4961 H |
| | rand_hop_mlp_open_l3 (> 256 KiB, ~3.15 eff. lanes) | 4.05 | 4.45 | i9p:4968 H |
| | Open chase stage (miss@32K 37.6%, @256K 15.0%, 1.158 loads/row) | 1.251 | 1.390 (pf 1.433) | i9f:56-58 |
| | conjugate_row_4b_l3 (456 KiB gather+scatter per row) | 4.2 | 6.1 | i9p:5125 M VM-derived |
| sequential | seq_read_l1l2_byte | 0.005 | 0.006 | i9p:4874 M |
| | seq_read_dram_byte (10T wall 0.0303) | 0.0475 | 0.3035 | i9p:4881 H |
| | seq_write_dram_byte (10T wall 0.062) | 0.0596 | 0.6196 | i9p:4889 H |
| | seq_memcpy_dram_byte (10T wall 0.0307) | 0.0282 | 0.3069 | i9p:4897 H |
| copy by length | word_copy_le16 (<= 16 B inline + slot lookup, per word) | 0.48 | 0.52 | i9p:4975 H |
| | word_copy_le32_avx2 / le64_avx2 (per word) | 0.66/0.90 | 0.72/1.02 | i9p:4996-5004 M |
| | long visit (> 16 B word, mean 99.8 B; measured #3877) | 8.685 | 9.43 | release-prices:43 H |
| | word_copy_long_exit (old 3-term fit; superseded by long visit) | 15.67 | 14.11 | i9p:4982 fit |
| | word_copy_chunk32_byte (hot L1/L2, per byte) | 0.015 | 0.017 | i9p:4989 M |
| control | branch_miss (one mispredict flush, ~17.8 cyc) | 3.36 | 3.65 | i9p:5146 H |
| elimination | elimination stage per step (incl. puts) | 9.73 | 10.86 (pf 11.00) | i9f:162 |
| | elim kernel V3 measured / floor | 6.88 / 4.91 | - / 5.33 | i9f:162 |
| | elim_step_l2_prod / elim_step_l2_v6 (excl. put) | 5.7/4.15 | 6.19/4.5 | i9p:5012-5019 H |
| | elim_step_l3_v4d (24 B node, 1.56 MiB arena) | 9.39 | 18.0 | i9p:5026 H |
| | put_inline_le16 / put_cold_gt16 / put_byte | 5.13/12.5/0.085 | 5.55/13.8/0.095 | i9p:5033-5047 |
| | elim_construct_strip / elim_seal_band / long band | 10.34/8.6/17.0 | 11.54/9.3/18.5 | i9p:5054-5068 |
| list/sort | radix_pass_4b / radix_pass_8b (per item per 8-11 bit pass) | 2.1/2.85 | 2.9/4.1 | i9p:5111-5118 M |
| | interval_isect (thin run vs band) | 6.4 | 7.4 | i9p:5089 M VM-derived |
| | rank_wavefront_op (wavelet/bitvector rank + shift) | 3.7 | 5.2 | i9p:5096 H |
| | hash_intern_word (word DAG + hash interning) | 65 | 75 | i9p:5104 M |
| | wire_row / wire_band | 0.185/7.5 | 0.214/8.65 | i9p:5075-5082 H |
| | pass1_thin_run / pass1_thick_strip | 0.80/11.2 | 0.86/12.1 | i9p:5167-5174 |
| CRC, RLE1 | crc_unfused_byte (separate pass) | 0.0481 | 0.0608 | i9p:5234 H |
| | settle_l1_byte (fused RLE1+CRC in L1 tiles) | 0.088 | 0.095 | i9p:5220 H |
| | rle1_unfused_byte (separate L3/DRAM pass) | 0.2274 | 0.25 | i9p:5227 H |
| front end | huff_sym / mtf_run | 1.2702/1.6833 | 1.449/1.88 | i9p:5153-5160 H |
| first touch | 4 KiB fresh page: kernel 3,049 + user 892 cyc (decoder-derived, 1T) | 744 ns @5.29 | 807 ns @4.881 | release-prices:77 prov. |
| | matched micro W=1: 3,725 + copy 1,013 cyc; W=10: 4,270 + 1,053 (populated 2,133) | | | release-prices:84-101 |
| non-Open model | bwt_build_lf per row; runs_fill 0.45/rec + 0.55/row; plain walk 0.35/row + jumps | 2.15 | x1.0846 clk | i9p:5244 model fit |
Non-Open (i9p:5244) also: seg_walk 0.20/row + 0.42/thin row, MLP-12 factor 0.44 on jump hops; cold fault
0.055 ms/MiB (1T), 0.105 (10T).

## 5. i9 primitive catalogue (physical i9, 1 pinned core, 233 blocks, bundle c7772c12; ns/unit, default build)
crc_pclmul 0.0624/B (crc_ref table 1.743); repeat_ssse3 (pshufb periodic fill) 0.0251/B; wildcopy_avx2 0.0595/B;
rle1_avx2 0.529/B (rle1_ref 0.952); zr_avx2 0.0528/B; nib_avx2 0.0625/B; count0_avx2 0.0496/B; hist_tiled
0.354/B; psum_avx2 0.296/run; cmp32_avx2 0.282/run; cmp8_ssse3 0.175/run; segscan_ref 0.644/run; svb_ssse3
0.240/run; p1_gap_ref 0.747/run; trans256 0.837/elem; pbig_sse2 0.252/elem; run_lanes_sse2 0.397/B; rank512
5.07/query; wavelet_step 5.43/query; sel64_ref 0.745/word (bmi2 1.906); pdep/pext_bmi2 0.443/word; pxor_clmul
0.273/word; b2i_bmi1 26.3/word64; mtf_ssse3 2.84/sym; chase_k4 0.450/row and chase_k8_gather (vpgatherdd)
0.951/row on a small catalogue working set (not Open's chase). Source: CM/results/primitive-catalogue.json.

## 6. VM (this container) and VM primitive timings (reject-only)
This container: 4 vCPU Intel Xeon @ 2.10 GHz (model 207), 48 KiB L1d, **2 MiB L2/core**, 260 MiB L3, AVX-512;
the i9 has 256 KiB L2, 20 MiB L3, AVX2 only. `baseline-vm.csv` (Open `invert_runs`, runs -> pre-RLE1 T, no
RLE1/CRC, 1 core, 233 blocks, harness at d71cf65e): 9 rounds, **median 0.9725 ns per BWT row** (203.93 ms x1;
7.68 ns per visit m), min 0.9378, max 1.0586 (rounds 0-8: 1.0512 0.9764 0.9553 0.9567 0.9378 0.9418 0.9725
1.0585 1.0586; ns_per_row = open_ns / n). Same span on i9 1T = 149.63 ms (ratio 0.734); on i9 par_fused
CPU excluding the settle share = 174.24 ms (ratio 0.854). Aggregate only: a random-access kernel whose working
set is 256 KiB-2 MiB is L2-resident here but L3 on the i9 (2.27 vs 10.32 ns dependent hop, 1T).
Paired-ratio rule: time candidate and Open on the same VM in interleaved rounds; ratio x i9 stage ms; reject if
even that optimistic projection exceeds the budget (twin screen: 3.213 x plain -> 71.73 ms vs 17.59: STOP).
List ranking on this VM type (frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md 984da167, random
single cycle, weights 1..15, ns/elem, m = 116,600 / 1,048,576): chase-1 7.79/64.83; chase-4 5.03 (VOID)/28.05;
chase-16 5.64 (VOID)/17.80; Wyllie pointer jumping 44.26/231.93; independent-set removal 75.21/110.53; sort-floor 12.19/78.42.
Bulk-op bench_primitives (OLDER VM: Skylake-SP 2.0 GHz; vm-bench-default.json 0d1fc7b1, 11 rounds, ns/unit
VM): rle_decode 0.408/B; rle_encode 1.012/B; build_lf counting sort 4.24/row; split_primary 3.25/piece;
hist_256 2.51/piece; filter_thin_runs 2.74/piece; scatter_flatq 4.63/m (2.31/thin byte); scatter_outq 7.16/m;
seg_scan_dom_gaps 2.38/strip; counting_sort_strips_rank 2.95/strip; gather_img_gaps_abs 3.62/strip; pass1
slot8 avx2 3.65/piece; rank_nodes 16.6/strip; classic 3-pass arena 30.6/strip. i9-10T/VM anchors on that VM:
pass1 0.389, rank 0.430, classic 0.378 (bulk median 0.389; primitive-prices.json 9784e134, [DERIVED] tags):
e.g. build_lf_counting_sort 346 ms x1, rle_decode 33.3, induce_from_lf lower bound 716 (n-m L2 hops).
synth-operation-holes VM (4 vCPU Xeon 2.3 GHz): nested composition body/shipped 1.971 (v1), 2.103 (v2); plain
12-lane chase 167.6 ms/pass = 6.31 ns/rank, probe/plain 3.213 (results/body-timing-vm.txt, twin-screen-vm.txt).

## 7. Worked recipe: pricing a hypothetical body against a hole
1. Name the hole: artefacts read -> written (holes.py:103-108 chain RawRuns, Syms, Runs, ThinQ, Strips, Arena,
   Induced, Bands, Links, Tour, Output). It replaces every op from the last read's producer to the last write.
2. Count the body's operations per primitive on the 233 blocks (captures; label oracle-derived counts and
   charge their acquisition), including acquisition, expansion and verification: CRC over out_bytes, RLE1 seams,
   primary row, periodic blocks (or the fallback, charged), malformed-input exits.
3. Price: body_ms_x1 = sum count_x1 x ns_10t / 1e6 (`CostPlanner.price_ops_ms_x1`, plan.py:205; 1T prices only
   for mode 1t). Terms outside atlas_primitives go in as labelled custom ms (e.g. settle 0.24 x 60.427 = 14.50
   on pf; rle1 3.63 + crc 12.75 on direct). Writing Output on direct adds first touch 41.34 (holes.py:154-161).
4. Compare with the bar budget (section 2) on par_fused (primary) and direct; per-unit allowance = budget x 1e6
   / count of the largest read unit (holes.py:221-223). For 10 GB/s use the cap column.
5. Wall check: `plan.py predict --mode 10t_par_fused --price-abs STAGE=0 ... --extra-ms-x1 BODY` or
   `IdeaSpec(price_abs_ns={...: 0}, extra_ms_x1=b)`; extra ms/ops are x4'd internally (plan.py:890).
   Everything at once: `python3 map/prices/price_body.py` (`verdict(reads, writes, ops_x1, custom_ms)`).
Example (price_body.out): Runs -> Output body = per maximal run 1 MLP L3 gather + 1 mispredict, per byte one
chunk32 copy, plus settle: 67.38 + 55.27 + 3.56 + 14.50 = **140.71 ms x1 pf**: clears the bar (180.85, margin
40.14), wall 91.07 ms x4 = 9.21 GB/s, misses the 10 GB/s cap 119.16. Direct: 183.93 (incl. first touch and
direct settle 16.38) vs 260.99: clears the bar, 7.21 GB/s, cap 90.72. Link reference prices inside holes.py
copies(): one more chase hop = chase ms / m = 1.433 ns pf, 1.605 direct; a spelled row avoided = 1.729 pf,
2.639 direct; LZ77 oracle parse z = n/42.5 phrases (results/links-copy-parse.txt: 41.7-43.3 B/phrase).

## 8. Caveats
pass1, elimination, chase, spelling, spell_settle, par_fused stage table: **stale** (V6b, BM8, P6/T5 ship after
the pins a736fc31 / 3271d52f); wiring, band_ns, 10T long visit, first touch: **provisional**. Release-profile
weights are model splits, not measured stages. holes.py CRC floor uses the 1T price 0.0481 even on 10T routes
(10T price 0.0608 gives 12.75). VM-derived i9 numbers (marked) used a different VM than this container.
