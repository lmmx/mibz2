# Price vocabulary for the paid inversion climb (`direct` route, 0.5.35 profile)

Mapping worker report for `explore--paid-inversion-climb` (lease 3c4e87b80f87), tree at origin/master `10ffe9de`.
Read-only. No timing was run. `plan.py predict` and `holes.py` were executed (a few seconds each). `holes.py`
rewrites `research/explorations/synth-operation-holes/results/holes.json`; the rewrite was byte-identical
(`cmp` against a copy taken before the run). The checks below used throwaway helpers outside the repository,
in `/tmp/claude-0/s/467982003294/scratchpad/tools/`: `direct_table.py` dumps the planner's stage table,
`price_hole.py` drives the holes API, `check_budgets.py` redoes the hole arithmetic independently, and
`direct_hole_table.py` builds the direct-route hole table with floors. Every number they produced appears here
with its formula, so the results do not depend on them.

**Units.** *ms x1* is CPU ms over the 431 blocks (233 Open) of `corpora/wikidata.bz2` at the i9's ten-thread
`decode_parallel` prices, which is the cost map's x4 CPU ms divided by 4. *Wall* is Wikidata x4, ten threads,
i9-10900K. Prices are i9 prices unless marked VM.

## 0. Numbers to carry

| quantity | value | source |
|---|---|---|
| direct-route CPU, whole call | **352.677 ms x1** (1,410.707 ms x4) | `plan.py predict --mode 10t_direct --release 0.5.35 -v` |
| materiality bar, 3% | **10.580 ms x1** | `holes.py:22` (`BAR`) times the total |
| modelled wall | 146.81 ms [146.06, 150.56], 5.71 GB/s, kappa 0.104 | same run |
| measured wall | 137.843 ms (0.5.35 release bench, median `api_s`); 135.9 ms [134.9, 141.3] (#3906 in-situ, 7 reps 134.9 to 141.3) | `results/release-prices.json` `boundaries.decode_parallel_x4_10t`; `research/explorations/contended-first-touch/readback/score.txt:55`, `extras.txt:9` |
| model overstatement | +8.96 ms wall (+6.5%) against 137.843, which is 21.5 ms x1; +10.9 ms against 135.9, which is 26.2 ms x1 | `plan.py boundaries` |
| x1 to wall | **0.41627 ms wall per ms x1** for a single-stage change (4 x kappa, kappa = 0.104066); **0.34796** for a composed change (times 1 - 0.1641); anchored to 135.9 ms, 0.38534 and 0.32211 | `plan.py:756-790`, `:51` |
| 10 GB/s | 83.88 ms wall. Needs an x1 cut of **135.0 ms (one stage) to 161.5 ms (composed)** anchored to 135.9, or 151.2 to 180.8 ms on the model's absolute scale | derived in §d |
| floors on any `Links -> Output` body | **61.28 ms x1** (first touch 41.34, CRC 12.75, stores 3.56, RLE1 3.63); `holes.py` charges 54.99 | §e |
| fresh-output DRAM floor (wall, not CPU) | 31.9 ms at the memory-controller ceiling, 33.2 ms in a measured W=10 micro, for 838.8 MB | `contended-first-touch/readback/extras.txt`, "838 MB output at the ceiling" |
| largest after-floor holes (direct) | `Links -> Output` 98.61; `Runs -> Links` 90.52; `RawRuns -> Runs` 63.54; `Syms -> ThinQ+Strips` 56.49 | §c |
| zero-cost consumer / constructor / inversion | **7.71 / 7.51 / 11.39 GB/s modelled**; 8.33 / 8.12 / 12.31 anchored to 135.9 | §d |

The last row is the campaign's strategic constraint. No single typed hole downstream of `Runs` reaches 10 GB/s
even at zero price. 10 GB/s needs about 77% (anchored) to 86% (absolute) of the whole non-floor inversion pool
removed. That pool is `Runs -> Output` less first touch and stores: 210.29 ms x1, or 7.92 ns per retained row.
What remains for construction and consumption together is 1.1 to 1.8 ns per retained row.

## (a) Stage prices on the direct route

The table is the planner's own `CostPlanner(release="0.5.35")._base_stage_table("10t_direct")`. The 0.5.35
overlay is at `plan.py:264-334`, on the 0.5.33 table built at `:490-505` from `results/i9-prices.json`
`stage_counters_i9.default.10t_direct`. That record is pin 3271d52f (`v0.5.33`), from
`origin/evidence:stage-counters-i9/run-20261219T092751Z`, 21-run medians, wall 193.562 ms including the output
release. ns are per unit on the route, and ms x1 = count x1 x ns. Status comes from `plan.py provenance`,
`stale_stages` (`plan.py:336-360`) and `price-provenance.json`.

| stage | unit (count key) | count x1 | ns/unit [lo, hi] | ms x1 | ms x4 | share | status |
|---|---|---:|---:|---:|---:|---:|---|
| magic_scan | output byte (`out_bytes_all`) | 209,700,196 | 0.0285 | 5.981 | 23.93 | 1.7% | STALE: atlas-magic-avx2 ships, priced before it |
| huffman_scan | symbol (`huff_syms_all`) | 24,978,868 | 1.4254 [1.4241, 1.4272] | 35.604 | 142.42 | 10.1% | current |
| mtf_rle2 | run (`mtf_runs_all`) | 16,326,954 | 1.9928 [1.9725, 2.0155] | 32.537 | 130.15 | 9.2% | current |
| pass1 | run (`mtf_runs_all`); count changes scale by (0.41 runs + 0.07 m + 0.29 strips)/0.77, plus a zero-fill weight for 11,506,895 B x1 at 0.045 ns/B | 16,326,954 | 2.1152 [2.1027, 2.1298] | 34.534 | 138.14 | 9.8% | STALE: the Open kernel changed since the pin |
| elim_construct | strip | 755,021 | 13.0051 | 9.819 | 39.28 | 2.8% | STALE: elim-v6b ships; also a VM share (0.18439) of the i9 induction total |
| elimination | step | 2,668,970 | 12.2392 | 32.666 | 130.66 | 9.3% | STALE: atlas-elim-bm8 ships; VM share 0.61344 |
| elim_seal | band | 827,858 | 13.0043 | 10.766 | 43.06 | 3.1% | STALE: kernel changed; VM share 0.20217 |
| wiring | retained row (`m`); weights bands 0.2338 / m 0.7662 | 26,567,581 | 0.5011 [0.4980, 0.7764] | 13.312 | 53.25 | 3.8% | PROVISIONAL: 0.65 x 0.7709, a paper estimate for wire-branchless (range 0.65 to 1.0); band_ns 3.76 [3.5, 8.06] is a VM price |
| chase_or_walk | retained row (`m`) | 26,567,581 | 1.6051 [1.5967, 1.6166] | 42.644 | 170.57 | 12.1% | STALE: chase-wide-const-bits (twelve lanes) ships, priced before it |
| spelling | retained row (`m`); weights first touch 0.3709 / LONG visits 0.1445 / rows 0.4846 | 26,567,581 | 4.1949 [4.1864, 4.2126] | 111.449 | 445.80 | 31.6% | STALE total (spell-inline-long ships); the split rests on provisional first-touch and long-visit prices |
| rle1 | output byte | 209,700,196 | 0.0173 [0.0171, 0.0175] | 3.628 | 14.51 | 1.0% | current |
| crc | output byte | 209,700,196 | 0.0608 [0.0602, 0.0609] | 12.752 | 51.01 | 3.6% | current |
| fallback_bwt | output byte | 209,700,196 | 0.0009 | 0.195 | 0.78 | 0.1% | current |
| other_overhead | output byte | 209,700,196 | 0.0324 | 6.789 | 27.16 | 1.9% | STALE: route plumbing changed; the 44.129 ms x4 output release was removed (`plan.py:292-298`) |
| **total** | | | | **352.677** | **1,410.71** | | |

**Per-unit counters on the route.** These come from `i9-prices.json` `stage_counters_i9.default.10t_direct`, with
the clock at about 4.88 GHz. Divide cycles by 4.881 to get ns. They are the inputs for pricing a body bottom-up
against the stage it replaces.

| stage | unit | insns/unit | cycles/unit | br-misses/unit | IPC | br-misses x4 | at 3.65 ns/miss, ms x1 |
|---|---|---:|---:|---:|---:|---:|---:|
| huffman_scan | symbol | 13.446 | 6.985 | 0.0477 | 1.93 | 4,761,502 | 4.34 |
| mtf_rle2 | run | 26.237 | 9.794 | 0.0665 | 2.68 | 4,343,987 | 3.96 |
| pass1 | run | 26.371 | 10.378 | 0.0832 | 2.54 | 5,431,702 | 4.96 |
| induction (3 stages) | step | 240.629 | 97.617 | 1.2112 | 2.47 | 12,930,140 | 11.80 |
| wiring (before x0.65) | row | 3.825 | 3.759 | 0.0554 | 1.02 | 5,888,199 | 5.37 |
| chase_or_walk | row | 8.798 | 7.825 | 0.0159 | 1.12 | 1,686,756 | 1.54 |
| spelling | row | 21.752 | 20.461 | 0.1574 | 1.06 | 16,730,005 | 15.27 |
| rle1 | byte | 0.091 | 0.084 | 0.0014 | 1.08 | 1,156,011 | 1.05 |
| crc | byte | 0.601 | 0.303 | 0.0003 | 1.98 | 282,610 | 0.26 |
| magic_scan | byte | 0.384 | 0.140 | 0.0006 | 2.75 | 474,146 | 0.43 |
| other_overhead | byte | 0.655 | 0.405 | 0.0003 | 1.62 | 287,573 | 0.26 |

My derivation: all mispredictions on the route are about 54.0 M x4, or 49.3 ms x1 at `branch_miss` 3.65 ns,
which is 14% of the call.

**Route factors** are direct-route cycles per unit divided by those of another route, from the same file:

| route | huffman | mtf | pass1 | induction | wiring | chase | spelling | crc |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| direct / 1T | 1.04 | 1.10 | 1.06 | 1.16 | 1.81 | 1.10 | 2.72 | 1.17 |
| direct / stream | 0.99 | 1.06 | 1.12 | 1.13 | 1.70 | 1.15 | n/a | n/a |

Spelling's 2.72 includes first touch, which lands in spelling on direct and in `rle1` (output append) on 1T. The
direct route runs decode_parallel(10) unpinned with SMT on, and its stage counters record the calling thread
plus 18 worker threads (`plan.py:760-762`). Kernel time is counted, so a page fault lands in the stage that
touches the page (`research/cost-map/stage-counters-i9/README.md` lines 21-30; direct costs +42% cycles over
stream for +12% instructions).

**Spelling decomposition** (`plan.py:312-326`), all ms x1:

- first touch 41.34 = 51,196.3 pages x (3,049 kernel + 892 user cycles) / 4.881 GHz
- LONG visits 16.10 = 1,707,792 x 9.43 ns (8.685 ns at 5.3 GHz rescaled to 4.881)
- rows 54.01 = 2.033 ns per row

`plan.py:372-376` adds a caveat: about 117 ms x4 (29.2 ms x1) of spelling CPU is neither 1-thread row work nor
first touch at the 1-thread price. It is carried on rows, so a row cut is credited with part of it. This is the
largest unexplained pool on the route.

**What is stale, and by how much.** The 0.5.35 default build ships these kernels (`Cargo.toml:55-68, 238-251`):
worker-kernel-stack, which bundles the twelve-lane const-BITS chase, P6 spell-inline-long, wire-branchless and
elim-v6b; plus retained-ranks, atlas-elim-bm8, atlas-settle-v6 and atlas-magic-avx2. Their stage prices predate
them. Their measured par_fused effects (`release-prices.json` `i9_arms_0535_members`, each against its
registered prediction) were:

- twelve-lane chase (r7b) 0.9559 against 0.9721
- P6 0.949 against 0.9771
- V6b 0.9783 against 0.9844
- wire-branchless (r7a) 0.9779 against 0.9841
- whole stack 0.9135 against 0.9177

**Derived, not measured:** the post-twelve-lane chase is about 0.98 ns a hop on par_fused, which is 152.292 ms
x4 less 48 ms over 106.27 M hops (`research/composition-probes/chase-prefetch-under-spelling/README.md:35`). Scaled
by the old direct/par_fused chase ratio 170.57/152.29 = 1.120, that is about 1.10 ns a hop, or **about 29.2 ms x1
on direct, against the table's 42.64**. P6 saved about 55.7 ms of CPU x4 on par_fused (13.9 ms x1). Those two
alone, about 27 ms x1, exceed the whole-call overstatement (21.5 ms x1 against 137.843). So either some direct
stage now costs more than its 0.5.33 price or kappa moved. Without a direct-route stage split this cannot be
resolved.

**Mechanical invalidations at HEAD.** `plan.py provenance` marks long_visit, first_touch (both),
`stream workers` and tail factors as INVALIDATED since de62367f. The cause is three file changes:

- `src/open/out_tail_tour/program.rs`: a `cfg(test)` witness counter only, `ACCEPTED_HERE`
- `src/placed/contiguous*.rs`: #3628, which grows the destination
- `src/parallel.rs`: #3910, a pool for pinned 1 to 5 threads

#3628's i9 run measured Wikidata x4 at 0.997 [0.980, 1.013] at 10 threads
(`frontier/deltas/2026-12-24-overnight-i9-readbacks.md`), so no effect on x4 direct prices is visible.

**Per-unit transfer to held-out blocks.** Distinct blocks cost 0.75 to 1.02 of the x1 per-unit prices in the
first run and 0.62 to 0.93 in a second, noisier one. The exception is Open's admission scan (`within_cap`):
0.3 to 0.4% of decode on x1 but 2.7 to 3.8% on distinct chunk c00, plus 12.3% of decode time in the 19 blocks it
refuses (`research/composition-probes/unit-price-drift/README.md:17-27`).

## (b) Atlas primitives for bottom-up bodies

These are all 47 entries of `results/i9-prices.json` `atlas_primitives` (definitions and sources in
`research/cost-map/calibrate_i9.py`, about lines 880-1245). ns per unit; `10T wall` appears only where the record
has one.

| primitive | 1T ns | 10T ns | 10T wall | unit | conf. | source (abridged) |
|---|---:|---:|---:|---|---|---|
| `seq_read_l1l2_byte` | 0.005 | 0.006 | | byte (L1/L2 scan) | MEDIUM | Skylake 2x32 B/cyc load ports; cross-checked by settle-crc & i9 CRC 0.0481 ns/B |
| `seq_read_dram_byte` | 0.0475 | 0.3035 | 0.0303 | byte (DRAM stream) | HIGH | i9-bandwidth-budget/run-20261207T025937Z: 1T 21.07 GB/s, 10T 32.95 GB/s |
| `seq_write_dram_byte` | 0.0596 | 0.6196 | 0.062 | byte (DRAM store) | HIGH | same: 1T 16.79 GB/s, 10T 16.14 GB/s |
| `seq_memcpy_dram_byte` | 0.0282 | 0.3069 | 0.0307 | byte (DRAM memcpy) | HIGH | same: 1T 35.42, 10T 32.58 GB/s |
| `rand_hop_l1_32k` | 0.944 | 1.024 | | 1-lane dependent load, W <= 32 KiB | MEDIUM | 5-cycle L1d load-to-use at 5.294/4.881 GHz |
| `rand_hop_l2_128k` | 2.27 | 3.91 | | 1-lane dependent load, 128 KiB | HIGH | distillate-i9/run-20261218T105848Z i9-l3-curve m2, k=1 and k=10 |
| `rand_hop_l3_1m` | 10.32 | 21.27 | | 1-lane, 1 MiB | HIGH | same |
| `rand_hop_l3_2m` | 11.02 | 24.55 | | 1-lane, 2 MiB | HIGH | same |
| `rand_hop_l3_4m` | 11.34 | 33.5 | | 1-lane, 4 MiB | HIGH | same |
| `rand_hop_dram_64m` | 78.71 | 87.83 | | 1-lane, 64 MiB | HIGH | same; i9-bw-budget chase1 81.0 ns |
| `rand_hop_dram_4lane` | 21.55 | 46.55 | | 4-lane DRAM line chase | HIGH | i9-bandwidth-budget chase4 2.97 GB/s 1T, 13.75 10T |
| `rand_hop_mlp_open_l1` | 0.60 | 0.67 | | Open 8-lane hop, L1 hit | HIGH | decomposed from the stage-counter chase + footprint-233 L1/L2/L3 split |
| `rand_hop_mlp_open_l2` | 1.15 | 1.33 | | Open 8-lane hop, L2 hit | HIGH | same, ~3.15 effective MLP lanes |
| `rand_hop_mlp_open_l3` | 4.05 | 4.45 | | Open 8-lane hop, L2 miss to L3 | HIGH | same |
| `word_copy_le16` | 0.48 | 0.52 | | word <= 16 B: inline copy + slot lookup | HIGH | stage counters + #3733 T0/T5 less long_spells; llvm-mca 1.85 cyc |
| `word_copy_long_exit` | 15.67 | 14.11 | | LONG word (> 16 B, mean 99.8 B) | HIGH (fit) | distillate-i9 m3 3-term OLS: **a coefficient, not a price** (see notes) |
| `word_copy_chunk32_byte` | 0.015 | 0.017 | | byte of 32 B AVX2 chunk copy, hot L1/L2 | MEDIUM | llvm-mca copy_long_avx2; cross-checked by v4d/top-3gram E (11.14 ms / 104.4 MB) |
| `word_copy_le32_avx2` | 0.66 | 0.72 | | 32 B inline slot copy | MEDIUM | atlas-pricing inline_width_kernel, +0.18 ns/word over le16 |
| `word_copy_le64_avx2` | 0.90 | 1.02 | | 64 B inline slot copy | MEDIUM | same, +0.42 ns/word over le16 |
| `elim_step_l2_prod` | 5.7 | 6.19 | | WordIET.step link update + branch, excl. put | HIGH | #3733 bench A 9.617 ns/step, 59.3% step / 40.7% put |
| `elim_step_l2_v6` | 4.15 | 4.5 | | V6 register-hoisted step | HIGH | #3733 V6 7.026 ns/step (BM11 6.36) |
| `elim_step_l3_v4d` | 9.39 | 18.0 | | step in 1.56 MiB L3 arena | HIGH | wavefront-column-runs/run-20261207T015325Z |
| `put_inline_le16` | 5.13 | 5.55 | | FlatSlice::put <= 16 B | HIGH | #3733 A + VM regression x 0.446 |
| `put_cold_gt16` | 12.5 | 13.8 | | cold put > 16 B | MEDIUM | #3733 B->V1 delta |
| `put_byte` | 0.085 | 0.095 | | byte to flat word tape | MEDIUM | VM 0.187 ns/B x 0.446 |
| `elim_construct_strip` | 10.337 | 11.543 | | thick strip arena init | HIGH | induction x 18.44% / strips |
| `elim_seal_band` | 8.6 | 9.3 | | sealed band | MEDIUM | VM 20.0 ns/band x 0.43 |
| `elim_seal_long_band` | 17.0 | 18.5 | | long-band copy surcharge | MEDIUM | VM 39.6 ns x 0.43 |
| `wire_row` | 0.185 | 0.214 | | row wired into links | HIGH | stage-counter wiring via m + bands OLS (R2 0.9843) |
| `wire_band` | 7.5 | 8.65 | | band dispatch + mispredict | HIGH | same (42% BadSpec) |
| `interval_isect` | 6.4 | 7.4 | | thin-run vs band interval intersection | MEDIUM | BandBipartite x 0.417 |
| `rank_wavefront_op` | 3.7 | 5.2 | | wavelet/bitvector rank + shift | HIGH | wavefront-column-runs wf1 |
| `hash_intern_word` | 65 | 75 | | word DAG node + hash interning | MEDIUM | v4d mat ~48.3 ms / 741.5k bands |
| `radix_pass_4b` | 2.1 | 2.9 | | one 8-11-bit radix pass, 4 B records | MEDIUM | sort-gather-vs-chase |
| `radix_pass_8b` | 2.85 | 4.1 | | same, 8 B records | MEDIUM | same |
| `conjugate_row_4b_l3` | 4.2 | 6.1 | | row conjugation (456 KiB gather + scatter) | MEDIUM | atlas-pricing search-harness, VM x 0.45 |
| `direct_bigram_contract_row` | 4.01 | 4.46 | | post-wiring bigram contract per row | MEDIUM | rank3_row_search.rs, VM x 0.384/0.427 |
| `fbucket_1hop_wire_row_k10` | 3.49 | 4.05 | | F-bucket 1-hop wiring surcharge per row | MEDIUM | fbucket_1hop_kernel.rs, VM x 0.293 |
| `branch_miss` | 3.36 | 3.65 | | one mispredicted branch | HIGH | bench-branch-misprediction-i9: P6->PB6 726.7k misses saved 2.44 ms |
| `huff_sym` | 1.2702 | 1.449 | | Huffman symbol | HIGH | stage counters (1T / stream) |
| `mtf_run` | 1.6833 | 1.88 | | MTF+RLE2 run | HIGH | same |
| `pass1_thin_run` | 0.80 | 0.86 | | thin run in Pass 1 | HIGH | hot-loop-chain-pass1 4.2 cyc/iter |
| `pass1_thick_strip` | 11.2 | 12.1 | | thick strip boundary in Pass 1 | MEDIUM | stage counters less thin runs |
| `pass1_out_zero_byte` | 0.045 | 0.045 | | byte zeroed by `out.resize` | HIGH | count is route-specific: 11,506,895 B x1 on direct |
| `settle_l1_byte` | 0.088 | 0.095 | | byte of L1-tiled fused RLE1+CRC | HIGH | stream spell_settle less spelling |
| `rle1_unfused_byte` | 0.2274 | 0.25 | | byte of separate RLE1 pass (1T) | HIGH | 1T rle1; **includes output append and first touch** |
| `crc_unfused_byte` | 0.0481 | 0.0608 | | byte of separate CRC pass | HIGH | 1T / 10t_direct crc (#3759 Table 1.1) |

**Other measured primitives on the i9.** The cost map does not ingest these, but they are usable bottom-up. The
first two are from `release-prices.json`:

- **LONG visit, measured:** 8.685 ns [8.523, 8.832] at 1 thread and 5.3 GHz, 45.69 to 46.81 cycles a visit, on
  the 0.5.35 build (`long-visit-pmu-i9/run-20261223T001034Z`, #3877). That is 9.43 ns at the 10-thread clock,
  but **contended 10-thread is not measured**.
- **First touch, per 4 KiB page.** At 1 thread, decoder-derived: 3,049 kernel + 892 user cycles. The #3906
  matched micro gives 3,725 kernel + 1,013 copy cycles at 5.29 GHz with one worker, and 4,270 + 1,053 (2,133
  copy cycles when the page is already populated) at 4.90 GHz with ten. Co-running adds 12% (4,738 to 5,323
  cycles a fresh page), which is 2.4 to 3.2 ms over 204,777 pages ten ways. In situ: 5,308 kernel cycles a fault
  over 218,452 faults at 4.89 GHz.
- **External catalogue.** `plan.py catalogue`, `results/primitive-catalogue.json`, physical i9 at 1 thread on the
  233 Open blocks, `bench-primitive-catalogue-i9`, sha256 c7772c12. These are isolated micro-kernels, not
  in-decoder prices; working sets are as recorded there.
  - Links to output: `chase_k4` 0.450 ns/row (scalar, software-prefetch K=4); `chase_k8_gather` 0.951 (slower:
    GDS-mitigated `vpgatherdd`)
  - CRC: `crc_pclmul` 0.0624 ns/B, against `crc_ref` 1.743
  - copies: `wildcopy_avx2` 0.0595 ns/B, `wildcopy_ref` 0.0566; `repeat_ssse3` (libdeflate repeat copy) 0.0251
    ns/B
  - RLE1 scans: `rle1_avx2` 0.529 ns/B, `rle1_ref` 0.952
  - counts and unpacking: `count0_avx2` 0.0496 ns/B; `svb_ssse3` 0.2405 ns/run; `sel64_bmi2` 1.906 ns/word;
    `pdep_bmi2` and `pext_bmi2` 0.443 ns/word; `rank512` 5.068 ns/query

**Rules for using them on the direct route:**

1. `price_ops_ms_x1` (`plan.py:205-217`) charges `ns_10t` on 10-thread modes, so count x1 x ns_10t / 1e6 gives
   ms x1. Most 10-thread values are 1-thread values at the 10-core clock, or stream-route prices.
   decode_parallel's own factors are 1.04 to 1.81 above them (the route-factor table in §a). Multiply a
   bottom-up body by the factor of the stage it replaces (1.10 for chase-like work, 1.16 for induction-like,
   1.81 for wiring-like).
2. `word_copy_long_exit` (14.11 / 15.67) is a regression coefficient. Use the measured 9.43 ns a LONG visit
   (the spelling weight above, 16.10 ms x1). The gap to 14 to 16 ns is unattributed
   (`research/cost-map/README.md:57-61`).
3. `rle1_unfused_byte` (0.25) is not a direct-route price. On decode_parallel RLE1 is a dictionary edit before
   the tour (`src/open/interval_rle.rs:387` `edited_length`; `docs/journal/2026-12-22-long-visit-residual.md:88-92`).
   The route's `rle1` stage costs 0.0173 ns/B, and Track T prices a run at 31.7 ns.
4. The three `rand_hop_mlp_open_*` prices are decomposed from the stale, eight-lane-era stream chase (62.2 /
   22.7 / 15.1% split gives 1.246 / 1.390 ns a hop). The shipped chase has twelve lanes and is about 0.98 ns a
   hop on par_fused (derived, §a).
5. `seq_write_dram_byte` measures stores into populated memory, so it includes the read for ownership. Fresh
   pages cost 5.16 KiB of DRAM traffic per 4 KiB page (1.05 read, 4.12 write). Populated pages cost 8.00 KiB
   (4.01 read, 3.99 write) (`contended-first-touch/readback/extras.txt`, "DRAM traffic per page").
6. `branch_miss` 3.65 ns is a flush price from one P6 to PB6 delta. Charge it per *added* misprediction
   (§f: nested composition's 2.57x mispredictions were the cost that step counts missed).

## (c) `holes.py`: possibility, budget, and how to price or add a hole

**Model.** The program is the nine-op chain at `holes.py:103-108`:

`scan+huffman` (RawRuns→Syms) → `mtf` (Syms→Runs) → `pass1` (Runs→ThinQ+Strips) → `arena` (Strips→Arena) →
`eliminate` (Arena→Induced) → `seal` (Induced→Bands) → `wire` (Bands+ThinQ→Links) → `chase` (Links→Tour) →
`spell+check` (Tour→Output).

`STAGES` (`holes.py:110-112`) maps each op to cost-map stages. Note that `scan+huffman` includes `magic_scan`,
and `spell+check` includes `spelling`, `spell_settle`, `rle1` and `crc`. `other_overhead` and `fallback_bwt`
are in no op. They count in the route total, and so in the bar, but no hole can remove them.

**Possibility** (`holes.py:186-192`, run at `:200`) is a functional-dependency test on **4,476 exhaustive small
blocks** (`bulk-operation-synthesis/blocks.py` `exhaustive_suite`). That suite is:

- binary n = 1..8: n <= 6 with every primary at limit 1; n = 7, 8 with primaries 0, n//2 and n-1
- the same with limit 2 at primary 0
- ternary n = 1..6: primary 0, and n//2 for n >= 3

That is 768 + 1,536 + 2,172 blocks. The reference chain is executed on each. A hole `reads -> writes` is refuted
if two blocks agree on `(header = (primary, limit), *reads)` and differ on `writes`. Three real BWT texts check
that the chain's `Output` is the text (`holes.py:202-206`).

This is necessary, not sufficient. It says the output is a function of the inputs on small blocks. It says
nothing about the cost of computing it, and it treats the header as free. Of 234 holes, 198 are possible. The 36
refuted ones are all "drop the queues" signatures: `ThinQ/Strips/Arena/Induced/Bands -> Output/Tour/Links`,
`ThinQ -> Bands/Induced/Arena`, `Bands -> Links`. Their direct budgets would have been up to 226.46 ms x1.

**Budget** (`holes.py:121-142`). `Route(mode)` builds `CostPlanner(release="0.5.35")`, takes the predicted
baseline stage `base_ms / 4` (x1), sums them per op, and computes:

- `base` = the best program cost found by `search.run_bottom_up_search(SUITE, ops, ...)` (Dijkstra over ops,
  deduplicated by observed signature, `max_depth` 10, `max_pops` 20,000, on `SUITE = fixed_suite()[:12]`)
- `saved(reads, writes)` = `base - best(ops + HOLE)`, where `HOLE` costs 0 and returns the reference values
- `budget = saved - BAR x route total`

Because the ops form a chain, `saved` is the sum of the stage ms of the ops the hole makes redundant. I
reproduced this for all 234 holes with independent chain arithmetic: **0 mismatches**. The `minimal` flag
(`:225-227`) drops a hole when a possible hole that reads a strict subset and writes a superset has at least its
budget. It is computed on `budget_pf`, but I found no hole whose minimality differs between routes.

**Known defects for direct-route use:**

1. The printed `ns_per_unit` is `budget_pf x 1e6 / N[unit]` (`:223`), from the par_fused budget. For direct,
   recompute `budget_direct x 1e6 / N[unit]`. For example, `Links -> Output` is 6.02 ns/m on direct, against
   3.41 printed.
2. The unit is the largest-count unit among the reads (`:221`). N uses Open-only counts (n 209,697,662; syms
   24,970,771; runs 16,320,934), which differ from the planner's `_all` counts by under 0.04%.
3. `floors()` (`:154-161`) charges first touch on direct only, CRC at the 1-thread price 0.0481 ns/B, and
   stores at `word_copy_chunk32_byte` 10T. It does not charge RLE1, although Output-writing holes absorb the
   `rle1` stage into their budget (see §e).
4. Every stage price it uses inherits the stale table in §a. Chase and spelling, the `Links -> Output` pool, are
   both stale.
5. Wall is not considered. Budgets are CPU ms x1.

**Pricing a new hole over existing artefacts.** `holes.py` has no command-line options. This snippet was
verified to run:

```python
import sys; sys.path.insert(0, "/home/user/mibz2/research/explorations/synth-operation-holes")
import holes
from holes import Route, possible, blocks, dsl, CHAIN, OPS, N, UNIT
small = [{**dsl.execute_program(CHAIN, b, OPS)[0], "header": (b.primary, b.limit)}
         for b in blocks.exhaustive_suite()]                    # ~seconds; 4,476 envs
di = Route("10t_direct")
reads, writes = ("Links",), ("Output",)
budget = di.saved(reads, writes) - di.bar                       # 159.892 ms x1
ok = possible(reads, writes, small)                             # True
ns_per_unit = budget * 1e6 / N[max((UNIT[a] for a in reads), key=N.get)]
after_floors = budget - sum(holes.floors(di).values())          # 104.90 (see §e for the correction to 98.61)
```

Importing `holes` does not write `results/holes.json`; only `main()` does.

**Adding a hole over a new artefact or representation**, for example a phrase list or a twin bitmap:

1. Append the name to `ARTS` in chain order and give it a unit in `UNIT`, with its count in `N`.
2. Write its meaning as an op function `fn(b, e) -> {name: value}` on small blocks, computed from upstream
   artefacts.
3. Add `op(name, reads, writes, fn)` to `OPS`, with its cost-map stages in `STAGES`. If no stage exists, add a
   price to `Route.ms` (the `{**self.ms, "HOLE": 0.0}` pattern shows how a priced op enters the search).
4. Possibility then needs the artefact's value on all 4,476 blocks. A representation whose meaning cannot be
   computed on tiny blocks cannot be tested this way.
5. The `main()` loop enumerates reads of size 1 and 2 over `ARTS[:-1]`, and writes as singles plus three pairs
   (`:212-216`). A new pair must be added to that list.
6. Rerunning `main()` rewrites `results/holes.json`. Do that only in a scratch copy, since the file lies
   outside this campaign's directory.

**Controls** (`holes.py:230-241`):

- `control_3940` (`Syms -> ThinQ+Strips`, par_fused): budget 57.63, body 45.6 (the record's own VM laps:
  `mtf x 97/69 + pass1 x 0.5/70.8`), affordable.
- `control_3993`: strict_rise budget 2.82 ns/run against body 8.77 to 10.08; two_range 2.06 against 6.78 to
  6.99; both rejected.
- `nested_composition`: `Strips -> Bands` budget 39.79, VM body ratio scaled to 93.38.

## (d) `plan.py predict`: how a candidate is priced, and x1 to wall

**Command line** (`plan.py:2357-2367`, `cmd_predict` `:2188-2230`):

```
python3 research/cost-map/plan.py predict --mode 10t_direct --release 0.5.35 \
  [--delta UNIT=SPEC]... [--price-delta STAGE=SPEC]... [--price-abs STAGE=NS]... \
  [--extra-op ATLAS_OP=COUNT_X1]... [--extra-ms-x1 MS] [--no-composition-overlap] [--idea-json FILE] [-v] [--json]
```

`SPEC` is one of `+20%`, `-15%`, `0.73x`, `+N`, `-N` or `=N` (`parse_delta_spec`, `:100-113`). Under 0.5.35,
named `--impl` ratios other than master are refused.

| knob | effect | where |
|---|---|---|
| `--delta UNIT=SPEC` | changes count x1 (`m`, `steps`, `bands`, `long_spells`, `out_bytes_all`, ...). Every stage priced on that unit rescales. Stages with weights use `sum_k w_k x ratio_k`: wiring {bands 0.2338, m 0.7662}; spelling {out_bytes 0.3709, long_spells 0.1445, m 0.4846}. Chase uses `m_ratio^1.15` (L2/L3 curvature), and pass1 uses (0.41 runs + 0.07 m + 0.29 strips)/0.77 plus zero-fill. | `:605-695` (weights `:627-636`, chase `:651-655`, pass1 `:666-679`) |
| `--price-delta STAGE=SPEC` | scales a stage's ns, and lo/hi by the same ratio | `:802-811` |
| `--price-abs STAGE=NS` | sets a stage's ns per its unit (the ns column of §a) | `:812-819` |
| `--extra-op OP=N` | adds N x1 x atlas `ns_10t` to CPU | `:889-890`, `:205-217` |
| `--extra-ms-x1 MS` | adds MS x1 CPU (x4 for wall) | `:889-890` |
| `constructor_override_x1_ms` / `consumer_override_x1_ms` | rescales pass1..wiring to a target (constructor). For the consumer on direct, sets chase = spelling = target x 4 x 0.5. **This deletes spelling's first touch and LONG part**, keeping rle1 and crc. Only the `atlas-rank` JSON reads these; `--idea-json` does not (`:2190-2200` against `:2011-2031`). | `:859-887` |

**Wall** (`_combine_wall`, `:756-790`): `wall = (sum of stage ms x4 + extra x4)/10 x eff`. Here
`eff = 149.791 / (1,439.38/10) = 1.04066`: the 0.5.33 call-only wall over its stage sum less the 44.129 ms
release (`release-prices.json` `release_boundary.10t_direct`), and `kappa = eff/10 = 0.104066`. The 0.5.35
table then lowers CPU to 1,410.71 x4 (wiring x0.65 removes 28.67) and prints 146.81. One ms x1 is therefore
0.41627 ms wall.

**Composition overlap** (`:51-81`, `:895-930`). The fit is `alpha = 0.1641`, by OLS through the origin on two
composed par_fused i9 readbacks, checked out of sample on #3772 (101.57 predicted against 101.13 measured). It
applies when at least two top-level stages improve by more than 0.05 ms x4, or one improves and one worsens. It
adds `alpha x (base - naive)` and never touches regressions. The three induction stages count as one top-level
stage (`TOP_LEVEL_STAGE`, `:58-62`). `extra_ms`/`extra_ops` are not stages: they never trigger overlap.

**Experiments** (my runs at HEAD; wall ms, model baseline 146.81):

| run | result |
|---|---|
| A `--extra-ms-x1 10.58` / B `-10.58` | +4.40 / -4.40 (exactly 3.00%) |
| C `--delta m=-10%` | naive 141.98, + overlap 0.79 = 142.77 (-4.03). Stage deltas x4: pass1 -1.24, wiring -4.08 (x0.9234), chase -19.46 (0.9^1.15), spelling -21.60 (x0.9515) |
| D `--price-abs chase_or_walk=0.98` | 139.89 (-6.91); one stage, no overlap |
| E `--extra-op branch_miss=1000000` | +14.60 CPU x4, +1.52 wall |
| F D plus `--extra-ms-x1 5` | -4.83; **overlap not applied** (a body charged partly as extra ms escapes the haircut) |
| G `--price-delta chase_or_walk=0.8x --price-delta spelling=0.9x` | overlap +1.34, -6.85 |
| H chase, spelling, rle1, crc all 0 | 87.49 (9.59 GB/s) after +11.64 overlap: even deleting the floors, no consumer reaches 10 GB/s in the model |
| I `--delta long_spells=-50%` | spelling -32.21 x4, wall -3.35 |
| J `--delta out_bytes_all=-10%` | magic, rle1, crc and spelling's first-touch part fall by 10%; overlap applied |
| K #3940 body on direct: `--price-delta mtf_rle2=1.4058x --price-delta pass1=0.00706x` | 139.47 (0.9500x, -7.34) after +1.44 overlap. **Measured 0.960 [0.952, 0.967]** (§f) |

**Ceilings, my runs via `IdeaSpec`.** "Floors kept" means spelling holds first touch + stores (44.90 ms x1)
and rle1 and crc stay at their stage prices.

| zero-cost operation | model wall, GB/s (overlap on / off) | anchored to 135.9 |
|---|---|---|
| `Links -> Output`, floors kept | 108.81 (7.71) / 101.35 (8.28) | 100.7 (8.33) / 93.8 (8.94) |
| `Runs -> Links` (constructor) | 111.63 (7.51) / 104.72 (8.01) | 103.3 (8.12) / 96.9 (8.65) |
| `Runs -> Output`, floors kept | 73.64 (11.39) / 59.27 (14.15) | 68.2 (12.31) / 54.9 (15.29) |
| a 10.58 ms x1 cut in one stage | 142.40 (0.9700) | |
| the same cut split over two stages | 143.13 (0.9749): the haircut takes a sixth | |

**10 GB/s requirement.** Wall 83.88 ms on the model's absolute scale allows 201.5 ms x1 of CPU: a cut of 151.2
(42.9%) if the cut is in one stage, or 180.8 (51.3%) if composed. Anchored by ratio (83.88/135.9 = 0.6172 of
the model's 146.81, so 90.61), the cut is 135.0 (38.3%) or 161.5 (45.8%). Against 137.843 it is 138.1 or 165.2.

## (e) Floors every `Links -> Output` body pays on the direct route

| floor | ms x1 | wall (x 0.41627) | price and status | alternatives on record |
|---|---:|---:|---|---|
| first touch of fresh output pages | **41.34** | 17.2 | 51,196.3 pages x 3,941 cycles / 4.881 GHz (`release-prices.json` `first_touch`, provisional) | Measured on the critical path: F = 12.5 ms (paced W=10), F + A = 17.3 ms (12.1% of 143.6), 18.5 with the 13,666 extra faults. Kept buffers save 14.5 ms (#3892) and 18.6 to 21.3 ms (#3903), but fresh semantics exclude them |
| CRC-32 | **12.75** | 5.31 | 0.0608 ns/B, the route's `crc` stage (current) | `holes.py` charges 10.09 (1-thread 0.0481). The tile CRC inside `emit` measured 0.043 ns/B, 8.9 to 9.1 ms (`long-visit-residual.md:82`). The sparse Frobenius fold is STOP (1.059 to 1.089 of shipped on fresh tiles; best case 1.4% of the i9 call) |
| byte stores | **3.56** | 1.48 | `word_copy_chunk32_byte` 0.017 ns/B x n (MEDIUM, an llvm-mca derivation) | the catalogue's wildcopy 0.057 to 0.060 ns/B at 1T in isolation would be 11.9 to 12.5 ms |
| RLE1 | **3.63** | 1.51 | route `rle1` 0.0173 ns/B (current); a dictionary edit before the tour | handling runs alone: 12,026 runs x 31.7 ns = 0.38 ms; `holes.py` omits this floor |
| **total** | **61.28** | 25.5 | | `holes.py`: 54.99 (first touch 41.34 + CRC 10.09 + stores 3.56) |

**After-floor budgets.** With `holes.py`'s floors and then the corrected ones: `Links -> Output` 104.90 / **98.61**
(and about 85 if the stale chase is corrected to about 29.2, §a); `Tour -> Output` 62.26 / 55.97;
`ThinQ+Bands -> Output` 118.21 / 111.92; `ThinQ+Induced -> Output` 128.98 / 122.69; `ThinQ+Arena -> Output`
161.65 / 155.36; `ThinQ+Strips -> Output` 171.47 / 165.18.

**Wall floors that do not convert through kappa.** These are maximums, not sums.

- **DRAM traffic for 838.8 MB of output.** Fresh pages: 31.9 ms at the memory-controller ceiling of 33.9 GB/s,
  33.2 ms measured for an unpaced W=10 micro that only faults and writes. Populated pages: 49.4 ms and 52.3 ms,
  because of the read for ownership (`extras.txt`). At 10 GB/s, fresh output alone uses 38 to 40% of the
  controller's capacity for the whole call. A kept or pooled buffer trades first touch for doubled traffic
  unless stores bypass the cache.
- **The tour round trip.** The current consumer writes the tour into the output buffer as packed u16 code pages
  (115,382 pages of 256 codes, `block-costs.tsv` `num_pages`; `src/open/out_tail_tour.rs:17-18`) and spells in
  place, evacuating 8,143,545 codes (30.65%). That traffic is in the chase and spelling prices, not a separate
  stage. At atlas byte prices it is about 2 ms x1, which suggests removing it alone cannot clear the bar.
- **One link read per retained row.** Any body that follows links pays m = 26,567,581 dependent accesses into
  445 KiB mean link tables (255 to 906 KiB; L2 is 256 KiB) unless it changes representation. The shipped twelve
  lanes reach about 0.98 to 1.10 ns a hop (derived). The twin screen kept 76% of link reads (`holes.json`
  part 2).

## (f) Known pricing errors, and transfer ratios

| record | forecast | measurement | lesson |
|---|---|---|---|
| #4010 nested strip composition (`Strips -> Bands`) | frozen plan counted steps: 858,878 nodes, 1,052,020 compositions + 446,349 hops, against 1,802,974 arena nodes / 2,668,970 steps; budget 39.79 ms x1 (pf); needed ratio 0.832 | VM body/shipped **1.9708 [1.8706, 1.9876]** (v1, 84.228 against 42.860 ms); v2 2.1030. Under callgrind v1 ran 1.518x the instructions and **2.570x** the mispredictions; cutting the word bytes written (v2, 59.2 to 12.9 MB) made it slower | step counts do not price a body; charge data-dependent branches at 3.65 ns and instructions per step (`synth-operation-holes/results/body-timing-vm.txt:4,7,9,10`; README:54-62) |
| #4010 part 2, twin copies | frozen scheme net +18.99 ms x1 (`T_twin_lanes`, direct), which clears the bar | probe/plain **3.2133 [3.1600, 3.3283]** on VM, so 71.73 ms x1 added against a 17.59 STOP limit. Callgrind: 2.79x instructions, 2.04x mispredictions. The full-charge recount is -11.31 | bookkeeping that makes a shortcut exact is the cost (`twin-screen-vm.txt:1-2`; `holes.json` `part2_links_output`) |
| #3940 front-ranks (`Syms -> ThinQ+Strips`) | `holes.py` control affordable (57.63 > 45.6). Through `plan.py` on direct, 0.9500 (run K). Registered: distinct 0.950 to 0.975 | i9: Wikidata x4 **0.960 [0.952, 0.967]**, jcc32 0.967; distinct **0.987** [0.979, 0.995]; SMALL GAIN | about 1.25x overstated on x4 and 2 to 4x on distinct blocks (`frontier/deltas/2026-12-24-overnight-i9-readbacks.md:15-19`) |
| 0.5.35 member arms (par_fused, i9) | registered savings | measured: v6b 1.39x, p6 2.23x, v6b+p6 1.22x, r7a 1.39x, r7b 1.58x, stack 1.05x of the registered saving (ratios in §a; CIs up to +-0.05) | individual arms under-predicted, and the stack is sub-additive by about 38% against the model's 16.4% `alpha`. `alpha` is calibrated only on par_fused stacks |
| model against measured boundaries (`plan.py boundaries`) | 0.5.35 profile | decode_parallel 146.81 against 137.84 (+6.5%; the 0.5.33 profile gave 193.56, +40.4%); par_fused engine 107.15 against 99.10 (+8.1%); in-memory lent 107.15 against 108.43 (-1.2%); stream lent 149.07 against 147.36 (+1.2%); BzReader x1 226.92 against 226.65; par_fused x1 1T 226.92 against 199.17 (+13.9%) | the direct model is about 21.5 to 26.2 ms x1 too dear, in stale stages |
| first touch | model 41.34 ms x1, which is 17.2 ms wall | critical path F 12.5 ms, F + A 17.3, 18.5 with extra faults. In-situ kernel CPU 237 to 248 ms x4 (218,452 faults x 5,308 cycles), against 119.8 ms x4 from the single-core PMU split. Accounting chain 119.8 → 137.9 → 142.6 → 176.1 → 237.0. A residual of 239 M cycles (49 ms CPU, 4.9 ms wall) is unnamed | CPU and wall shares of first touch differ; price it in wall (`extras.txt:10-19`) |
| `retrospective-validation.json` | various | Zorich naive prediction **wrong sign** (stage 0.616 predicted, 1.246 measured). V6 kernel-to-1T over-predicts by 2.3 pp (it omitted a +62% elim_construct memset). LIMIT sweep errors +16.8, +8.7, -8.3, -13.8 pp. FlatQ 1.0424 predicted, 1.1459 on the i9. Composed overlap within +-0.65 ms; fused settle, T5 and V6b match | count-changing ideas need their side costs counted |
| single-thread fused settle | RLE1+CRC priced at 102 ms | appending finished bytes alone costs 90 of the 102, mostly first-touch faults (`dead-ends.tsv`, single-thread-fused-settle) | on the 1T route, "rle1" is mostly output append and first touch |
| decode-parallel prefault | wall gain | i9 wall 0.818 but CPU **1.0285** > 1.02 (STOP) | wall gains bought with CPU fail the CPU gate |
| owned huge pages for first touch | | VM x4 0.875, fragmentation gate failed (1.159 / 1.53) | allocation-policy wins carry gates beyond wall |
| long-visit residual | 14.1 ns a LONG visit (map) | 46 cycles = 8.5 to 8.8 ns measured. Uniform-64 single-thread fresh -8.6 to -9.1% did not transfer to 4 threads | the map's long-word coefficient is not a price; 1T fresh wins need multi-thread confirmation |
| packed-pair walk in L3 | ceilings 0.81 to 0.84 | paid 1.76 to 4.57x; independent-gather floor 0.76 to 1.2 ns/row | gathers cost more than counted |
| chase prefetch under spelling | | break-even needs about 1.9 ns a hop more latency than this VM shows. Lane state in memory, a prefetch a hop and loop exits cost 0.4 to 0.7 ns a hop (STOP; `chase-prefetch-under-spelling/README.md:30-39`) | the i9's whole chase is about 0.98 ns a hop; there is little latency left to hide |
| wide-lane chase | | the VM's 2 MiB L2 hides latency; gather 1.116 / 1.150 | VM L2 differs from the i9's 256 KiB |

**VM to i9 transfer by mechanism class** (`frontier/DECODER.md:65`;
`docs/notebook/2026-11-28-vm-i9-transfer-ledger.md`):

- **S, serial scanner (n = 4):** median 1.05x (0.99 to 1.13) base, 1.01x (0.99 to 1.03) JCC.
- **W, compute/ALU (n = 3):** median **0.45x** (0.20 to 0.47). Examples: CRC32 ring 0.20x; #1274 0.21 to 0.45x;
  #1053 at one worker 0.47x; the v0.5.18 batch 0.36 to 0.41x. The branchy scalar pre-scan is 0.80 to 1.00x
  (10T 0.62 to 0.78).
- **W, MLP or latency hiding (n = 2):** **1.37x** (1.24 to 1.50) base, 1.85x (1.73 to 1.97) JCC (#1217, #1312).
  This holds only when 8-worker RSS stays within 1.01x; #1053's +4.19 MiB flipped it to -0.28x at 8 workers
  (the L3 cliff).
- **Failure modes:** #1119's JCC flag reverses sign on Comet Lake-S (-0.19x W, -0.14x S).
- **CI EPYC bridge:** about 1.0x (0.92 to 1.10).

For this campaign, a latency-hiding consumer body (chase-like) should be expected to transfer at above 1x. A
compute body (CRC-like, ALU) should be expected to transfer at 0.2 to 0.5x, unless its VM gain came from the
memory system.

## Top-8 hole budgets on the direct route, reproduced

All holes are possible. Each budget = sum of the removed ops' direct stage ms x1 less 10.580. `holes.json` and
my independent chain arithmetic agree to the printed precision for all 234 holes.

The chain ms x1 on direct: scan+huffman 41.586, mtf 32.537, pass1 34.534, arena 9.819, eliminate 32.666,
seal 10.766, wire 13.312, chase 42.644, spell+check 127.829. They sum to 345.693; adding other_overhead 6.789
and fallback 0.195 gives 352.677.

**By budget, all possible holes:**

| # | hole | json | independent | ops removed | ns/unit, direct (printed, pf) | minimal |
|---|---|---:|---:|---|---|---|
| 1 | RawRuns → Output | 335.11 | 335.113 | all nine | 13.42/syms (10.17) | yes |
| 2 | Syms → Output | 293.53 | 293.527 | mtf .. spell+check | 11.75/syms (8.53) | yes |
| 3 | RawRuns+Syms → Output | 293.53 | 293.527 | same | 11.75/syms | no |
| 4 | Runs → Output | 260.99 | 260.990 | pass1 .. spell+check | 15.99/runs (11.08) | yes |
| 5 | RawRuns+Runs → Output | 260.99 | 260.990 | same | 10.45/syms | no |
| 6 | Syms+Runs → Output | 260.99 | 260.990 | same | 10.45/syms | no |
| 7 | RawRuns+ThinQ → Output | 226.46 | 226.456 | arena .. spell+check | 8.52/m | no |
| 8 | RawRuns+Strips → Output | 226.46 | 226.456 | same | 9.07/syms | no |

**Minimal holes only** (the more useful list), with the after-floor budget (`holes.py` floors / corrected):

| # | hole | direct budget | after floors | ns/unit, direct | removed |
|---|---|---:|---|---|---|
| 1 | RawRuns → Output | 335.11 | 280.12 / 273.83 | 13.42/syms | everything |
| 2 | Syms → Output | 293.53 | 238.54 / 232.25 | 11.75/syms | mtf onward |
| 3 | Runs → Output | 260.99 | 206.00 / 199.71 | 15.99/runs | pass1 onward |
| 4 | ThinQ+Strips → Output | 226.46 | 171.47 / 165.18 | 8.52/m | arena onward |
| 5 | ThinQ+Arena → Output | 216.64 | 161.65 / 155.36 | 8.15/m | eliminate onward |
| 6 | RawRuns → Tour | 207.28 | (no output floors) | 8.30/syms | all but spell+check |
| 7 | ThinQ+Induced → Output | 183.97 | 128.98 / 122.69 | 6.92/m | seal onward |
| 8 | ThinQ+Bands → Output | 173.20 | 118.21 / 111.92 | 6.52/m | wire onward |

Three worked lines: #4 = (9.819 + 32.666 + 10.766 + 13.312 + 42.644 + 127.829) - 10.580 = 226.456;
#7 = (10.766 + 13.312 + 42.644 + 127.829) - 10.580 = 183.971; #8 = (13.312 + 42.644 + 127.829) - 10.580 = 173.205.
Corrected floors: 173.205 - 61.281 = 111.924.

**Mid-chain holes that matter for a round** (direct budget, ms x1):

| hole | budget |
|---|---:|
| Links → Output | 159.89 (6.02 ns/m; after floors 98.61) |
| Syms → Links | 123.05 |
| Tour → Output | 117.25 (55.97 after floors) |
| Runs → Links | 90.52 (5.55 ns/run) |
| ThinQ+Arena → Tour | 88.81 |
| RawRuns → Runs | 63.54 (2.54 ns/sym) |
| Syms → ThinQ+Strips | 56.49 |
| ThinQ+Strips → Links | 55.98 |
| ThinQ+Bands → Tour | 45.38 |
| Strips → Bands | 42.67 (56.51 ns/strip) |
| Links → Tour | 32.06 (1.21 ns/m) |
| ThinQ+Induced → Links | 13.50 |
| ThinQ+Bands → Links | 2.73 |
| Induced → Bands | 0.19 |
| anything → Arena | -0.76: below the bar on direct |

Of the possible holes, 47 are minimal on direct with a positive direct budget.

## Not covered

- No timing of any kind. No new i9 or VM measurement, so every "derived" number above (post-twelve-lane chase
  about 29.2 ms x1, P6 about 13.9 ms x1, misprediction shares) is an interpolation.
- No direct-route stage split at 0.5.35 exists. I did not build one, so the staleness of 9 of 14 stage prices
  (§a) is quantified only in total (21.5 to 26.2 ms x1), not per stage.
- I did not fetch `origin/evidence` bundles. The i9 numbers are quoted from the repository's JSON, journals and
  deltas, with their recorded evidence references, and were not re-derived from raw samples.
- Neither the 10-thread contended LONG-visit price nor a 10-thread contended first-touch price per page exists
  on record. I quote the 1-thread and matched-micro values.
- The `jcc32` stage counters (`stage_counters_i9.jcc32`) were not tabulated. Only `default` was used.
- The par_fused route's table and holes were read only where needed for comparison, not mapped in full.
- I did not check the `primitive-catalogue.json` arms' working sets or applicability to decode_parallel beyond
  their recorded stages and dead-end notes.
- Lean semantics, proof obligations and code seams are outside this report (other map files).
- `plan.py predict-corpus`, `atlas-rank` and `--lean-json` / `--counts-tsv` were not exercised.
