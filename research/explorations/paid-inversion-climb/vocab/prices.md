# Measured primitive prices (i9 atlas, research/cost-map/results/i9-prices.json)

Read with `tools.atlas()`. ns at ten threads (`ns_10t`, the objective's) and one thread. These are measured
or calibrated primitive prices, not bounds; each row's source and confidence are the atlas's own. A body's
PRICED cost is counts (captures or x1 aggregates) times these, plus a stated mispredict count times
`branch_miss`. Corrections learnt from measurement are appended below the table, never edited in.

| primitive | ns 10t | ns 1t | unit | source | confidence |
|---|---:|---:|---|---|---|
| `branch_miss` | 3.65 | 3.36 | one mispredicted branch pipeline flush | origin/evidence:bench-branch-misprediction-i9 (P6->PB6: -726.7k misses saved -2.44 ms) | HIGH |
| `conjugate_row_4b_l3` | 6.1 | 4.2 | row conjugation new_edges[sigma[i]] = code | sigma[next[i]] (456 KiB gather+scatter) | Measured in research/atlas-pricing/search-harness across 233 Open blocks (247-348 ms VM x 0.45 i9/VM) | MEDIUM |
| `crc_unfused_byte` | 0.0608 | 0.0481 | byte checksummed by separate L3/DRAM CRC-32 pass (1T direct) | stage-counters-i9 1t / 10t_direct crc 21-run median (#3759 Table 1.1) | HIGH |
| `direct_bigram_contract_row` | 4.46 | 4.01 | post-wiring direct literal-bigram contract+compact pass per retained row (is_elim + new_id + compact) | Measured in rank3_row_search.rs across 233 Open blocks (277.6 ms VM for Max-Cut A->B, scaled via matched 8L-chase VM/i9 ratio 0.384x 1T / 0.427x 10T) | MEDIUM |
| `elim_construct_strip` | 11.543 | 10.337 | thick strip arena init | stage-counters-i9 induction x 18.44% elim_construct share / strips (#3759 Table 1.1) | HIGH |
| `elim_seal_band` | 9.3 | 8.6 | surviving band sealed out of elimination arena | cost-map VM elim_seal regression (20.0 ns/band, R2=0.986) x 0.43 i9/VM, cross-checked against #3759 elim_seal | MEDIUM |
| `elim_seal_long_band` | 18.5 | 17.0 | long band (> 16 B) copy surcharge in elim_seal | cost-map VM elim_seal regression (39.6 ns/long_band, R2=0.986) x 0.43 i9/VM | MEDIUM |
| `elim_step_l2_prod` | 6.19 | 5.7 | L2 WordIET.step link update + branch (excl. put) | #3733 kernel bench A (9.617 ns/step total) decomposed via cost-map steps/puts split (59.3% step, 40.7% put) | HIGH |
| `elim_step_l2_v6` | 4.5 | 4.15 | L2 WordIET.step reg-hoist V6 (excl. put) | #3733 kernel bench V6 (7.026 ns/step total; BM11 reaches 6.36 ns/step) | HIGH |
| `elim_step_l3_v4d` | 18.0 | 9.39 | L3 WordIET.step in 24B/node 1.56 MiB arena (top-3gram v4d) | wavefront-column-runs/run-20261207T015325Z (data/i9/): v4d prop 160.89 ms x 70% / 12.00M steps (1T); 10T scaled by m2 2 MiB L3 contention | HIGH |
| `fbucket_1hop_wire_row_k10` | 4.05 | 3.49 | extra scalar super-interval F-bucket 1-hop skip wiring surcharge per retained row (K=10 peak -12.5% m) | Measured in fbucket_1hop_kernel.rs across 233 Open blocks (+316.4 ms VM over 35.3 ms AVX2 wire_baseline, scaled via matched wire VM/i9 ratio 0.293x 1T / 0.340x 10T) | MEDIUM |
| `hash_intern_word` | 75.0 | 65.0 | word DAG materialisation + hash-table interning | wavefront-column-runs/run-20261207T015325Z (data/i9/): v4d mat (~48.3 ms / 741.5k bands) | MEDIUM |
| `huff_sym` | 1.449 | 1.2702 | Huffman symbol decoded | stage-counters-i9 huffman_scan 21-run median (#3759 Table 1.1) | HIGH |
| `interval_isect` | 7.4 | 6.4 | L-order thin-run vs dst-band interval intersection + pair count | BandBipartite v2_B2/v2_B4 (7.184M isect, 100-133 ms Haswell VM) x 0.417 i9/Haswell-VM | MEDIUM |
| `mtf_run` | 1.88 | 1.6833 | MTF+RLE2 run decoded | stage-counters-i9 mtf_rle2 21-run median (#3759 Table 1.1) | HIGH |
| `pass1_out_zero_byte` | 0.045 | 0.045 | byte actually zeroed in pass1 out.resize(n+16, 0) (count is path-specific; NOT full out_bytes on pooled 10T) | 0.045 ns/B came from a 1T OLS intercept where runt blocks shrink Scratch::ll (decode-1t refills 0.815 B/B = 170.96 MB x1); does NOT apply as a full-buffer fill to 10t_par_fused where pooled buffers keep their length (0.037 B/B cold+warm, 0.0016 B/B steady state; #3840, research/explorations/pass1-out-zero-audit/REPORT.md) | HIGH |
| `pass1_thick_strip` | 12.1 | 11.2 | thick strip call boundary + recording in pass1 | stage-counters-i9 pass1 minus thin runs & out.resize floor / 755k strips | MEDIUM |
| `pass1_thin_run` | 0.86 | 0.8 | thin run processed in pass1 (AVX2 Slot8 OutQ push) | hot-loop-chain-pass1 (4.2 cyc/iter = 0.793 ns at 5.294 GHz) + stage-counters-i9 pass1 | HIGH |
| `put_byte` | 0.095 | 0.085 | byte copied to flat word tape during elimination | cost-map VM elimination regression (0.187 ns/put_byte) x 0.446 i9/VM ratio | MEDIUM |
| `put_cold_gt16` | 13.8 | 12.5 | cold FlatSlice::put (> 16 B out-of-line tape concat) | #3733 B->V1 cold-outlining delta (-3.27 ms) + cost-map put_bytes slope | MEDIUM |
| `put_inline_le16` | 5.55 | 5.13 | non-empty FlatSlice::put concat (<= 16 B inline) | #3733 kernel bench A + cost-map VM regression (11.5 ns/put x 0.446 i9/VM) | HIGH |
| `radix_pass_4b` | 2.9 | 2.1 | one 8-to-11-bit counting/radix scatter pass over 4B records (L2/L3) | sort-gather-vs-chase sort-floor + BandBipartite bsort scaled to i9 | MEDIUM |
| `radix_pass_8b` | 4.1 | 2.85 | one 8-to-11-bit counting/radix scatter pass over 8B records (L2/L3) | sort-gather-vs-chase sort-floor (12.19 ns/elem at m=116k) scaled to i9 / 2 passes | MEDIUM |
| `rand_hop_dram_4lane` | 46.55 | 21.55 | 4-lane DRAM line chase (64 B) | origin/evidence:i9-bandwidth-budget/run-20261207T025937Z: chase4 2.97 GB/s 1T, 13.75 GB/s 10T | HIGH |
| `rand_hop_dram_64m` | 87.83 | 78.71 | 1-lane dependent load (W = 64 MiB DRAM) | origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 64 MiB); i9-bw-budget chase1 81.0 ns | HIGH |
| `rand_hop_l1_32k` | 1.024 | 0.944 | 1-lane dependent load (W <= 32 KiB L1d) | Skylake 5-cycle L1d load-to-use (bench/moonshot/calibration.json) at 5.294/4.881 GHz | MEDIUM |
| `rand_hop_l2_128k` | 3.91 | 2.27 | 1-lane dependent load (W = 128 KiB L2) | origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 128 KiB, k=1 and k=10) | HIGH |
| `rand_hop_l3_1m` | 21.27 | 10.32 | 1-lane dependent load (W = 1 MiB L3) | origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 1 MiB, k=1 and k=10) | HIGH |
| `rand_hop_l3_2m` | 24.55 | 11.02 | 1-lane dependent load (W = 2 MiB L3) | origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 2 MiB, k=1 and k=10) | HIGH |
| `rand_hop_l3_4m` | 33.5 | 11.34 | 1-lane dependent load (W = 4 MiB L3) | origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 4 MiB, k=1 and k=10) | HIGH |
| `rand_hop_mlp_open_l1` | 0.67 | 0.6 | Open 8-lane interleaved hop (L1 hit <= 32 KiB) | Decomposed from stage-counters-i9 chase_or_walk 21-run median + footprint-233.tsv L1/L2/L3 split | HIGH |
| `rand_hop_mlp_open_l2` | 1.33 | 1.15 | Open 8-lane interleaved hop (L2 hit 32..256 KiB) | Decomposed from stage-counters-i9 chase_or_walk + m2 L2 latency / ~3.15 effective MLP lanes | HIGH |
| `rand_hop_mlp_open_l3` | 4.45 | 4.05 | Open 8-lane interleaved hop (L2 miss -> L3 > 256 KiB) | Decomposed from stage-counters-i9 chase_or_walk + m2 L3 latency / ~3.15 effective MLP lanes | HIGH |
| `rank_wavefront_op` | 5.2 | 3.7 | BWT wavelet/bitvector rank + F-band shift (native POPCNT; base=5.05 ns 1T) | wavefront-column-runs/run-20261207T015325Z (data/i9/): wf1 166.5 ms nat / 214.2 ms base / 44.6M ops | HIGH |
| `rle1_unfused_byte` | 0.25 | 0.2274 | byte expanded by separate L3/DRAM RLE1 pass (1T direct) | stage-counters-i9 1t rle1 21-run median (#3759 Table 1.1) | HIGH |
| `seq_memcpy_dram_byte` | 0.3069 | 0.0282 | byte (DRAM memcpy) | origin/evidence:i9-bandwidth-budget/run-20261207T025937Z: 1T memcpy 35.42 GB/s, 10T 32.58 GB/s | HIGH |
| `seq_read_dram_byte` | 0.3035 | 0.0475 | byte (DRAM stream) | origin/evidence:i9-bandwidth-budget/run-20261207T025937Z: 1T read 21.07 GB/s, 10T 32.95 GB/s | HIGH |
| `seq_read_l1l2_byte` | 0.006 | 0.005 | byte (L1/L2 scan) | Skylake 2x32 B/cyc L1/L2 load ports; cross-checked by settle-crc & i9 CRC 0.0481 ns/B | MEDIUM |
| `seq_write_dram_byte` | 0.6196 | 0.0596 | byte (DRAM store) | origin/evidence:i9-bandwidth-budget/run-20261207T025937Z: 1T write 16.79 GB/s, 10T 16.14 GB/s | HIGH |
| `settle_l1_byte` | 0.095 | 0.088 | byte settled by L1-tiled fused RLE1+CRC (spell_settle) | stage-counters-i9 10t_stream spell_settle minus spelling / 209.7 MB | HIGH |
| `wire_band` | 8.65 | 7.5 | band dispatch + branch misprediction in wiring | stage-counters-i9 wiring (42% BadSpec, 12.5% BrMiss) decomposed via cost-map m+bands OLS | HIGH |
| `wire_row` | 0.214 | 0.185 | retained row wired into links/codes table | stage-counters-i9 wiring decomposed via cost-map m+bands OLS (R2=0.9843) | HIGH |
| `word_copy_chunk32_byte` | 0.017 | 0.015 | byte (32B AVX2 unaligned chunk copy in hot L1/L2 spelling) | llvm-mca copy_long_avx2 + L2/L3 latency; cross-checked by v4d/top-3gram i9 E (11.14 ms / 104.4 MB) | MEDIUM |
| `word_copy_le16` | 0.52 | 0.48 | short word emission (<= 16 B inline copy + slot lookup) | Decomposed from stage-counters-i9 spelling & #3733 T0/T5 minus long_spells; llvm-mca 1.85 cyc RThroughput | HIGH |
| `word_copy_le32_avx2` | 0.72 | 0.66 | 32B inline slot copy (1x AVX2 vmovdqu; SSE2=0.85 ns 1T) | Measured in research/atlas-pricing/search-harness inline_width_kernel (233 blocks, 15 rounds): +0.18 ns/word over le16 in AVX2 (50% 64B store splits + 2.15x dict L1d misses) | MEDIUM |
| `word_copy_le64_avx2` | 1.02 | 0.9 | 64B inline slot copy (2x AVX2 vmovdqu; SSE2=1.35 ns 1T) | Measured in research/atlas-pricing/search-harness inline_width_kernel (233 blocks, 15 rounds): +0.42 ns/word over le16 in AVX2 (100% 64B store splits + 9.4x dict L1d misses) | MEDIUM |
| `word_copy_long_exit` | 14.11 | 15.67 | LONG word emission (> 16 B branch/lookup + copy, mean 99.8 B) | distillate-i9 m3 3-term OLS (R2=0.9883 1T, R2=0.9838 10T) in i9-prices.json | HIGH |

Stage prices (direct route, x1 CPU ms, 0.5.35): scan+huffman 41.586, mtf 32.537, pass1 34.534, arena 9.819, eliminate 32.666, seal 10.766, wire 13.312, chase 42.644, spell+check 127.829; total 352.677, bar 10.58.
Floors every Output writer pays (x1 ms): first touch 41.34, CRC 10.09, stores 3.56 (#4010 `floors`).
Per-visit context: chase 42.644 ms / m 26,567,581 = 1.605 ns a visit; spell+check minus floors = 72.8 ms = 2.74 ns a visit
(cost-map weights; the i9 PMU readback long-visit-pmu-readback.md puts all visit work at 4.1-4.2% of the call,
about 14.5-14.8 ms x1: an open pricing conflict, UNKNOWN until resolved).

## Corrections learnt from measurement (append-only)

- 2026-12-24 (principal, derived; UNKNOWN until measured): **byte-proportional spelling time is not removable
  by visit changes.** spell+check 127.829 - first touch 41.34 - CRC 10.09 - stores 3.56 = 72.84 ms x1. The
  i9 PMU readback (frontier/deltas/2026-12-22-long-visit-pmu-readback.md; stops-c L257) puts all visit work,
  control flow and bytes, at 4.1-4.2% of the call, about 14.5-14.8 ms x1. The other ~58 ms x1 (0.277 ns per
  output byte) is memory-system time of writing 209.7 MB of fresh output (write-back bandwidth, TLB, LONG
  sources), consistent with `seq_write_dram_byte` (0.62 ns/B at ten threads saturated, 0.06 at one). A body
  that removes visits or copies phrases still writes every output byte, so its saving is bounded by the
  chase (42.6), the visit work (~14.8), Program::record and wiring, about 60-70 ms x1, not the 112.8 ms
  `copies(..., oracle=True)` credits (#4010 C_lz77_oracle `saved`). Charge Output-writing bodies the ~58 ms
  byte-proportional term unless they change the output's memory behaviour, and say so.
- 2026-12-24 (principal, callgrind, deterministic counts): shipped direct route instruction and simulated
  mispredict counts per stage on three capture blocks are in [../captures/callgrind.md](../captures/callgrind.md):
  Program::record about 11-12 Ir a visit, the 12-lane chase about 8-10, Program::emit 16-20 (CRC 2-5),
  elimination's FlatSliceElim 5-11 Ir and 0.05-0.11 simulated mispredicts a visit.
- 2026-12-24 (map/prices.md, reproduced there): **floors for Output writers are 61.28 ms x1, not 54.99**:
  first touch 41.34 + CRC 12.75 (direct stage, 0.0608 ns/B) + stores 3.56 + RLE1 3.63 (0.0173 ns/B). The
  after-floor Links->Output budget is 98.61, and about 85 once the stale chase price is corrected.
- 2026-12-24 (map/prices.md, derived): **the stage table's chase (42.64) is stale**; the shipped twelve-lane
  chase is about 29.2 ms x1 (0.98 ns a hop on the i9 x 1.12 direct-route factor). Nine of fourteen direct
  stage prices are 0.5.33-era; the model is 21.5-26.2 ms x1 too dear overall. Budgets that credit removing
  the chase at 42.64 overstate by ~13.4 ms.
- 2026-12-24 (map/prices.md): route-wide mispredictions about 54.0M at x4 = 49.3 ms x1 (14% of the call):
  spelling 15.27, induction 11.80, wiring 5.37. 10 GB/s needs 77-86% of the 210.29 ms x1 non-floor inversion
  pool removed (7.92 ns a retained row): no single hole suffices; composition is required.
- 2026-12-24 (map/harness.md): kernel-level screening exists: `map/harness-kit/kernel_patch.py` (hole_replay)
  replays shipped code in tiers R = Runs->Output, L = Links->Output, T = Tour->Output with fresh mmap output;
  VM upper bounds needed to clear the bar: R 0.961, L 0.938, T 0.917 (0.913/0.862/0.816 with the 0.45x
  compute-transfer prior; MLP bodies 0.972/0.955/0.940).

## Corrections from the completed map (2026-12-24, map/theory-*.md, map/literature.md, map/stops-*.md)

- **A removed visit saves 2.17 ns realistic, 2.6 optimistic** (chase 1.10 corrected or 1.605 stale, plus
  visit work 0.557, wire_row 0.214, record ~0.22); the one direct measurement (dead-ends.tsv:249) gives
  1.93 ns per removed code. The m thesis's 4.02 ns overstates every m cut by 1.55-1.85x. Removing every
  visit is worth at most 60-70 ms x1.
- **Currency law** (map/theory-structure.md): discovering an exact structure costs at least one dependent
  access per level (1.33 ns at L2 with MLP, 4.45 at L3), plus wire_band 8.65 ns per new band (42% bad
  speculation), plus detection. Psi_S has 14,438,638 labelled pieces on x1 (0.954 r, 1.84 rows a piece):
  any operation on Psi_S pieces pays about once per 1.84 rows.
- **Spelling at ten threads sits at the measured DRAM write price**: 209.7 MB x 0.6196 ns/B = 129.9 ms x1
  against spell+check 127.8. Visit-structure changes do not remove byte-proportional time.
- **First touch on the critical path is 12.5 ms wall (8.7% of the fresh call) at ten workers** (L260);
  helpers move fault work rather than remove it; NT stores, per-block MADV_POPULATE_WRITE (slower) and
  MADV_HUGEPAGE (compaction, 1.95x) are STOPs (stops-b.md section 9, stops-c.md section 9).
- **Identifier streaks**: literal streaks of 33-64 visits (GUID-like Q-id$UUID 29.39%, 40-hex SHA-1 9.07%,
  other 4.13%) hold 42.59% of m on x1 (36.57% held out); 68.27% of them in L runs of length 1. Every exact
  copy source that lets the walk resume is a neighbour strand: 99.97% within +-16 ranks.
- **Held-out regime differs**: m/n 0.2247 against 0.1267 on x1, 4.45 against 7.89 bytes a visit, LONG
  61.49% against 81.29% of bytes, median 207K against 102K visits a block. Price both.
- **Construction IPC**: eliminate runs 136.1 Ir at 10.83 ns and 5.294 GHz (IPC 2.37); a 4-wide core caps an
  interleaving saving at 40.7% of 32.666 ms = 13.3 ms (two-block AMAC induction, literature.md), ~1.7 expected.
- **Literature**: no external mechanism has a credible paid ceiling above the bar; libsais 2.12.3 inverts at
  1.090x Open's kernel. Run-length methods need n/r in the hundreds; Wikidata has n/r = 12.8-13.9.

## Corrections from the climb's first cells (2026-12-24, principal; supersede the stage table where they apply)

| quantity | stale | corrected (x1 ms) | status | source |
|---|---|---|---|---|
| eliminate | 32.666 (0.5.33, 12.24 ns a step) | **18.2-24.6** (6.8-9.2 ns a step): lower from the BM8/A kernel ratio 0.5558 default / 0.6116 jcc32, upper from the measured V6b 0.9783 and BM8 0.9905 whole-call effects | PRICED (derived, not measured) | synth/INV1/induction.md:18-24 |
| magic_scan | 5.98 (before atlas-magic-avx2) | **3.60** (DRAM-bound: 11.85 MB x 0.3035 ns; 2.31 if cached) | PRICED | synth/INV1/huffman.md:21-28 |
| scan+huffman | 41.586 | **37.9-39.2** | PRICED | synth/INV1/huffman.md:27 |
| huffman symbols a lookup | - | 2.033 x1, 2.007 held-out (the shipped kernel is already multi-symbol) | MEASURED by replay on real tables | synth/INV1/huffman.md:165 |
| inverse MTF/RLE2 | - | issue-bound: 31.62 fused slots a literal at 0.771 ms x1 a slot; exact floor of the movable part 15.23 slots (no byte-granular cross-lane permute in AVX2) | PRICED; lane-swap body PROVED exact | synth/INV1/mtf.md, mtf--2--check.md |

Screening rule (from C-huff-3): a cache keyed on block content (tables, dictionaries, join rules) hits only on
x4's repeated copies when no x1 block repeats it (0 of 1,398 x1 and 0 of 1,962 held-out table vectors repeat), so
it is a phantom winner on x4. Price every cross-block reuse on x1 order and on the held-out blocks, never on x4
repetition.

## Memory traffic of the shipped call (2026-12-24, principal broadcast from the climb; MEASURED unless marked)

- In-situ IMC traffic of the 0.5.35 direct x4 call at 10 workers: **4.121 B per output byte** (reads 1.80, writes
  2.31; 3 reps 4.114-4.138) at 25.45 GB/s, **75.1% of the 33.9 GB/s** whole-machine ceiling. Source: bundle
  `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz` (sha256 6239a09c...), uncore_imc rows the
  scorer never reported; read with `synth/C/scripts/l3evict_imc.py` (synth/C/b-seed-sys-output-l3-evict.md s2).
- Floor 1.407 B/B: fresh pages (1.061 KiB read + 4.115 KiB written a 4 KiB page) plus the compressed input read
  twice (scan and Huffman).
- **Induced 2.709 B/B (65.7% of the traffic)**: 1,282 KB read and 1,156 KB written a block, about one 1.2 MB
  per-worker scratch evicted by the output stream and fetched again every block (live 886-941 KB, HWM 1,564 KB).
- **Bound E2 (PRICED from MEASURED):** every body that leaves B/B unchanged is capped at 4.121 x 838.8 MB / 33.9
  GB/s = 102.0 ms wall = **8.23 GB/s**. 10 GB/s needs <= 3.39 B/B (<= 2.88 B/B at 85% sustained): every 10 GB/s
  composition must remove at least 0.73 B/B, realistically 1.24 B/B.
- The cold scratch also costs CPU stall: wiring on the direct route runs scalar `wire_fwd_edges_aa` and measures
  **20.42 ms x1** on the i9 (#3718 counters, v0.5.33; range 13.3-20.7), not the table's 13.312 (a paper discount
  for an AVX2 kernel this route does not run); +7.63 ms of it is backend stall (9.22 ns a band) from the cold
  Links tail (synth/INV1/wiring.md s1). Other stages' share of the scratch stall is not yet attributed (UNKNOWN).
- Elimination joins after BM8: copy work 5.51-7.44 ms x1 (16.9-22.8% of the stale stage); any join deferral pays
  >= 1.08 ns a join, bound 9.11 ms x1 (synth/C/b-seed-dyn-rope-elim-fused-sealwire.md).

## Calibration (rule 8, 2026-12-24; synth/CAL/VERDICT.md)

- The screen passes at the checked stage only. A single pricer underprices copy/skip bookkeeping by about 2.4x
  (twin copies 29.44 against measured 71.7); checked prices still sit at 0.73-0.78x: read checked bookkeeping
  with a 1.3x margin.
- Realisation factor (one point, #3940 front ranks): checked est about 21.0 ms x1 against about 14.1 realised on x4
  (0.67x) and about 4.6 on held-out. A checked est near the bar is not yet a likely wall win; say so explicitly.
- Structural pre-filter: for a body that saves work in one stage and adds it in another, price both sides with
  free bookkeeping first; if the net is below the bar, stop there.

## Whole-call reconciliation (2026-12-24, from the composition cell; synth/C/w-feed-w-composition.md)

- The measured 0.5.35 call is **329.4 ms x1 of CPU** at 135.9 ms wall, kernel time 59.2 ms x1; the 352.677 stage
  model is 23.3 ms high. The corrected stage table (321.1-328.8) comes within +0.6 to +8.3 of the measured call.
- **Contended first touch is 70.2 ms x1 in situ** (218,452 faults x 5,308 cycles = kernel 59.2, plus 11.0 of
  fresh-line user work), not the 41.34 priced: the 28.9 excess is the unattributed spelling pool.
- The per-fault kernel cost rises **65-158 cycles a fault per GB/s of DRAM traffic**: a saving that leaves traffic
  unchanged pays a 5.6-13.6% tax, and a traffic cut earns a first-touch credit (UNKNOWN transfer; price it).
- All ten workers are busy; serial work plus idle is 4.15 ms of the wall. The fresh-output path (first touch,
  CRC, RLE1, stores, byte memory) is about 120.2 model ms x1, 37% of the call, untouched by inversion bodies.
- Added capacity traffic costs 1.8-9.0 ms x1 per B/B in situ (geometric mean 4.05; from L194 res:2/res:0 and the
  8-against-10-thread cell; synth/C/b-seed-sys-output-l3-evict--1--check.md s4.4).

## Corrections from the route-STOP verification (2026-12-24T19:00Z; synth/C/w-route-stop--verify-*.md)

These supersede earlier lines of this file and of map/prices.md:441 where they differ.

- **#3940's realisation was misread (it points the other way).** The scorer's 0.960 is a whole-process wall ratio
  (read + call + verify + exit, base 256.6 ms). The call itself (`api_s`, base 137.7 ms) is 0.9307 default /
  0.9232 jcc32 (front-ranks bundle b9f4af46): -9.42 / -10.44 ms wall = 24.4-27.1 model ms x1, i.e. **1.16-1.29x
  the checked screen's 21.0**, not 0.67x. Withdraw the "realisation factor 0.67x" of the calibration block; a
  checked single-body estimate on this route has so far realised at or above its price. Always read `api_s`, never
  the process wall, when converting a measured ratio.
- **Composition factor c.** 1.051 is a default-build-only paired geomean carrying two cold first runs
  (worker-kernel-stack bundle ad3175ca); paired medians give 0.87-0.89, jcc32 0.830. Stacks of 4-9 planner-priced
  bodies at ten workers: 22 cells, median 0.712 (quartiles 0.586-0.877). Use c ~0.88 robust, 0.7-0.8 central.
  Super-additive pairs exist: #3437 C x E joint/sum 1.247 (i9), V6b+P6 1.22 / 1.44. No multi-body stack has been
  measured on 10t_direct.
- **Held-out call.** Measured fresh first call at 0.5.35 on wikidata-distinct-1200 (output-reuse bundle
  4cc6dcbb): x1.652-1.672 the x4 call a byte (3.65-3.68 GB/s), user CPU x1.78-1.82 a byte, not x1.31-1.38.
- **First touch.** Of the 70.2 ms x1 in situ, the output pages are about 55.0 (the rest: 13,666 scratch faults
  2.95, an unnamed residual 12.25); the excess over the 41.34 priced is about +13.7.
- **Visit free oracle** at the corrected chase price: 42.9 ms x1 (38.1 net of E1's chase share), not 54.3.
- **Route STOP (10 GB/s on 10t_direct, fresh output, ten workers): stands under all three lenses.** Reopen paths:
  (a) a visit body >= 75-97 ms x1 net (above the oracle); (b) a measured direct stack c >= 1.05-1.15 with every
  family at its ceiling and a traffic cut >= 0.73 B/B; (c) reused output memory; (d) owner levers on first touch:
  fresh-output page size (16-64 KiB folios PRICED 27.9-47.9 ms x1; 2 MiB owned 17.9-34.9) or first-touch helpers
  on the idle SMT siblings (PRICED 42.0-53.5 after 10-30% interference). (c) and (d) are Louis's decisions.
- **Consequence for ranking.** Traffic-neutral bodies still move the call from 6.1 toward the 8.2 GB/s E2 cap,
  so the 10.58 ms x1 bar stays the materiality test; a body that also cuts B/B earns the fault-coupling credit
  (65-158 cycles a fault per GB/s) and lifts E2, so price its traffic in B/B alongside its CPU.
