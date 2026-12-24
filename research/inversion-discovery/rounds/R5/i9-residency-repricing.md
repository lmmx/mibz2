# R5 i9-residency-repricing: every live CONDITIONAL re-priced under the i9 cache hierarchy

State: FINAL (2026-12-24). Inventor, round R5. Build-free: Python 3 + numpy on the captures plus arithmetic on
block-costs.tsv and the R2 census. Scripts and raw outputs are in rounds/R5/i9-residency-repricing/.
**Verdict: CONDITIONAL, scoped.** Two members of the gather-free construction family stay alive on the i9, and
their residency is neutral: P8-SIMD K-T and P10-SIMD K-T. Every chase-region CONDITIONAL is STOP on the i9.
Every VM rejection in this set is robust on the i9. Only one VM-rejection channel can reverse (see Verdict), and
none of the eight mechanisms uses it.

## Question
Earlier screens mixed VM timings with i9 primitive prices. The two cache hierarchies differ:
- **VM:** 48 KiB L1d, 2 MiB L2 per core, 260 MiB L3.
- **i9-10900K:** 32 KiB L1d, 256 KiB L2 per core, and a 20 MiB L3 shared by 10 threads, so about 2 MiB per block
  in flight (map/prices.md s6).

For each live CONDITIONAL or PROMISING mechanism:
- list every random-access table touched per event, with its per-block size;
- decide its i9 residency and map each access to a price row;
- compare with Open's own tables for the same work;
- give the corrected charged cost (x1 pf), the corrected margin against the hole's bar, and the direction of the
  VM-to-i9 bias relative to Open.

Then: which VM rejections are robust on the i9, and which might reverse?

## Mechanism or bound (exact)

### Method
1. **Table sizes.** Each table's size per block comes from Open counts (block-costs.tsv) and the R2 census
   (rounds/R2/cut-orbit-bands/all233.*.jsonl), for all 233 Open blocks (s1).
2. **Residency.** A contiguous random-access table of S bytes gets an L2 hit rate of min(1, C_eff/S) on the
   i9, with C_eff = 224-256 KiB. That is 256 KiB minus up to 32 KiB for streams, lane state and stack. The
   uniform-random LRU model is used for s6.
   - Write-once streams barely evict a hot table. Their per-set insertion rate is about 1/60 of the table's
     reuse rate at P8 sizes (s6 note).
   - Up to about 2 MiB, a table is L3-resident. Beyond that it is DRAM-class at 10T.
3. **Price rows** (map/prices.md s4, 10T):
   - L1 / L2 / L3 hits: rand_hop_mlp_open_l1/l2/l3 0.67 / 1.33 / 4.45 (i9p:4954-4968) for MLP access;
     rand_hop_l2_128k 3.91 and rand_hop_l3_1m 21.27 (i9p:4912, 4919) for dependent chains.
   - seq_* rows for streams, checked at wall level for DRAM (prices.md s0).
   - branch_miss 3.65 (i9p:5146).
4. **Calibration** against Open itself (s2, s3) and against the P10 cachegrind fact.
5. **Class factors** for the visits each mechanism removes (s4 tour-tier census).
6. **Base ledgers.** Each mechanism starts from its latest frozen ledger, and only i9 corrections are added (s7):
   - R4 simd-realisation FINAL: P8-SIMD, tower, lazy claim;
   - R1 check FINAL: V5-D;
   - R4 lyndon-thin-predictor FINAL: C-thin;
   - R1 literal-streaks: skip-wiring;
   - R1 oracle-price-list check: the allowance.

### Calibration facts
- **C1: the chase is Open's only stage with an i9 residency term.** Open's links are 4 B x m: 398 KiB median,
  254-905 KiB, and over 256 KiB on 232 of 233 blocks.
  - The i9 price decomposition of Open's chase splits visits 62.2% L1, 22.7% L2 and 15.1% L3:
    1.390 ns per visit at 10T (calibrate_i9.py:901-904). The L3 tier is 0.151 x 4.45 = 0.672 ns, which is
    **48% of the chase price**.
  - Priced at L2, those visits would save (4.45 - 1.33) x 0.151 x m = **12.52 ms x1 (1.55 bars)**. This
    premium is i9-only.
  - Within-Open VM-to-i9 stage ratios (s2; stage-times-vm.tsv, a reference VM capture of an older Open with an
    unrecorded VM type, so ratios only): chase 0.772 at 1T (0.885 pf), against arena 0.350, elimination 0.451,
    seal 0.431 and pass1 0.493.
- **C2: Open's construction exposes no residency term.**
  - The elimination live set (16 B NarrowArena nodes, out_scratch_flat.rs:2187, plus the tape) is 272 KiB
    median and over 256 KiB on 144 blocks. Yet elimination scales like pass1 (C1 ratios).
  - A line model of the P10 cachegrind blocks (s3) predicts 75.1K L2 misses for Open elimination + seal,
    against 65.6K measured. **67% of the modelled lines are write streams** (tape, bands, inline, LONG).
- **C3: P10 cachegrind.** The run used I1/D1 32 KiB 8-way and LL 256 KiB 4-way on the first 12 Open blocks
  (1 2 3 5 7 9 11 12 13 15 17 19; lane.rs:2036-2050 takes the first `limit` blocks). simulate_prb has
  **76.6K L2 misses against Open elimination + seal's 65.6K** (1.17x).
  - The prb line model gives 61.1K (Mv32 table 37.5K, word log 9.9K, records 13.6K) plus 15.5K of
    capacity/conflict excess.
  - So about 53K (69%) of prb's misses are random table reads inside its dependent one-lane chain: 4.4K per
    block, 1.76 misses per band against Open's 1.50.
  - The counts are similar, but the exposure differs: Open's misses are streams, prb's sit on the critical path.
    The VM's 2 MiB L2 hides both.
- **C4: the removed visits are the cheap ones on the i9** (s4; 8 blocks, 4 fit and 4 held). A 12-lane tour model
  measures the LRU stack distance of link-line loads, with tiers at 512 and 4096 lines priced at the MLP rows.
  Class factors relative to the average visit:

  | class | factor |
  |---|---:|
  | twin rows (lazy-claim skip proxy) | 0.936 |
  | long repeats (lcp >= 64, earlier time; V5-D member proxy) | 0.900 |
  | literal rows in thin runs of width 2-16 (skip-wiring) | 0.940 |
  | rest | 1.071 |

  Only the factors are used: the model's absolute miss rates run about 25% above footprint-233.tsv.
- **C5: GDS.** On the physical i9, chase_k8_gather (vpgatherdd) costs 0.951 ns per row against 0.450 for scalar
  chase_k4 (prices.md s5; catalogue note: "slower than scalar K=4 on GDS-mitigated CPUs"). The VM is not
  GDS-affected, so VM gather timings flatter AVX2 gather kernels by about 2.1x per element.

### Open's own tables for the same work (s1, per block, KiB median / max)
| work | Open table | size | i9 residency |
|---|---|---:|---|
| Strips->Bands | arena 16 B x init_nodes | 125 / 201 | L2 |
| | tape (put_bytes) | 142 / 306 | L2/L3 edge; stream |
| | elimination live (arena + tape) | 272 / 487 | > 256 KiB on 144 blocks; misses are streams (C2) |
| | band records 16 B, inline16, LONG bytes | 55 / 106, 20 / 47, 30 / 58 | streams |
| Links->Output | links 4 B x m | 398 / 905 | L3 on 232 blocks; 15.1% L3 tier (C1) |
| | codes 2 B x m (per-lane fresh pages) | 199 | streams |
| | chase live (links + codes) | 597 / 1357 | within the 2 MiB L3 share on all blocks |
| Runs->Output | records 2 B x mtf_runs; queue 2m; output n | 119 / 362; 199 / 452; 879 (mean) | streams |

### The re-pricing table (x1 ms pf; budgets from map/holes; bar 8.05 pf, 10.58 direct)
| mechanism (hole, budget) | random tables per event, size (KiB med / max) | i9 residency (VM) | access -> row | corrected charged cost | corrected margin | VM-to-i9 bias vs Open | verdict |
|---|---|---|---|---|---|---|---|
| **P8-SIMD K-T**, gather-free, balanced K=3 (R4 FINAL; Strips->Bands 39.79) | SoA piece table 16 B x 1.065 pieces: 95 / 147 (W2 pair 190 / 293); word log + records are streams | L2: 100% of lane-steps W1, 99.4-99.9% W2 (L2) | lane-step mlp_open_l2 1.33 + issue/drain (R4 S1); miss -> mlp_open_l3 4.45; refill branch_miss | F 29.87-31.26 / M 40.17-41.56 / R 57.43-58.82 | F +8.5..+9.9 / M -0.4..-1.8 / R -17.6..-19.0 | Residency neutral. The VM flatters any gather form (C5): the walk16 port is 1.08-5.71 ns per lane-step on the i9 (R4) against 2.85 on the VM | CONDITIONAL, unchanged (~1 bar at F only). S2 verified to <= 0.35 ms |
| **P10 prb scalar** (P10 STOP) | Mv32 window table 32 B: 190 / 293 (cachegrind 186 KB); path cache (L1) | L2 edge; 53K dependent table misses on 12 blocks at i9 geometry (L2) | exposed miss: rand_hop_l3 - rand_hop_l2 (8.05 1T, 17.36 10T) or the MLP difference 3.12 | 66.4-84.9 (1.39-1.77x Open; the VM gave 1.32-1.40x) | -26.6..-45.1 | **VM understates prb by +3.2..+17.9 ms**: its misses are dependent, Open's are streams (C2, C3) | STOP, robust and strengthened |
| **P10-SIMD**, per-lane path caches | gather form: as P8 walk16. K-T form: SoA 95 / 147 plus per-lane path caches (sequential, L1/L2) | L2 (L2) | K-T lane-step (R4 tiers); cache store per own lookup; reuse search + refill per band; branch_miss | gather form 43.5-66.7 (s5). **K-T: F 22.6-23.8 / M 32.3-33.5 / M with P10.2-realised band control 34.7-40.8 / R 50.2-53.5** | K-T: F +16..+17 / M +6.3..+7.5 / M-realised +5.1..-1.0 / R -10.4..-13.7 | The VM flatters the gather form (GDS). The K-T form is residency-neutral | Gather form STOP on the i9. **K-T form CONDITIONAL, 0.9-1.6 bars at M-realised: the best construction candidate on the i9** |
| **R2 tower** (R4: STOP for AVX2; Strips->Bands 39.79) | walk tables 125 / 228; output streams 117 / 191 | L2 on all 233 blocks; tables + streams > 256 KiB on 61 blocks (L2) | event mlp_open_l2 1.33 (A1) -> realised 3.08-4.10 ns (R4) | F 33.86-34.69 / M 40.07-40.90 / R 46.27-47.10 | +5.1..+5.9 / -0.3..-1.1 / -6.5..-7.3 | Neutral | STOP (R4), unchanged by residency |
| **R1 lazy claims** (Links->Output 90.61; R4 CONDITIONAL) | links 398 / 905 (Open's); byte scratch n = 879 (n <= 900,000 B; sequential per lane); claim records (L1) | walk live set 1.28 MB, emission 1.76 MB: L3 at the 2 MiB share (L2 on the VM) | scratch memcpy: chunk32 0.017 (hot, needs L2-windowed emission) .. seq_memcpy_dram 1T 0.0282 (L3 bracket). DRAM: 0.3069 CPU (64.4 ms) and **wall 129.4 ms x4 > Open 107.15** | margin form (c_t 0 / 0.179 / 0.359, R4 tiers) | F +4.8..+2.4 / M +1.3..-1.1 / R -2.3..-4.6 | **VM overstates it**: its scratch and links sit in the VM's L2. R1's DRAM column used a wall price as CPU. Skipped twins are cheap (0.936) | **STOP-leaning on the i9.** The DRAM scratch is void (bandwidth). CONDITIONAL only with an L2-windowed scratch and c_t <= 0.24 ns (<= 0.12 ns with an L3 scratch at the 0.0282 bracket) |
| **R1 Lyndon C-thin** (R4 FINAL STOP; forest DP realised 6.06 vs bar 8.05) | forest: run index 4r + DP 8 B x thin runs, 321 / 1031; chain walk: run table 8r, 438 / 1406; sealed bands 55 (merge, sequential) | L2-miss share 0.31-0.40 (forest), 0.50-0.56 (run table): L3 (L2) | lookup: K-T M 1.77 / 16-ary 3.68 / rank_wavefront_op 5.2; DP read: MLP mix 2.42 / dependent mix 10.0 | net 7.30 (most favourable) / 5.73 / -1.73 | -0.75 / -2.32 / -9.78 | VM overstates it (all tables in its L2) | STOP, robust |
| **R1 group-motion-lcp V5-D** (check FINAL: direct +11.21 vs 10.58, pf +6.83 vs 8.05; A1 free) | links 398 / 905 for 3,481,155 pre-pass link steps; band bitmap m/8, 12 / 28 (L1); dictionary ~40 KB (L2) | links L3-class; group-order L2-miss share 0.43-0.50 (L2) | h 1.605 / 1.433 (chase order); mlp_open_l2/l3 mix (group order, MLP); rand_hop 10T mix (dependent) | direct 10.50 (chase order) / 6.06-6.84 (group order, MLP); pf 6.19 / 1.15-1.94 | direct -0.08 / -3.7..-4.5; pf -1.86 / -6.1..-6.9 | VM overstates it (links in its L2; saved members are 0.900x the average visit) | **STOP on both routes.** The check's nominal direct CONDITIONAL does not survive the i9 tier correction |
| **R1 literal-streaks skip-wiring** (ThinQ+Bands->Output 99.60; R1 STOP) | Q 2m 199 / 452 (forward stream); J_side 4 B per thin-run row, ~208 (written, then read in lockstep); validity bitmap m/8 (L1) | J_side + Q exceed L2 between pre-pass and wiring: L3 streams (L2) | seq_read_l1l2 0.006 (R1 low end) -> 0.03 per B L3 stream (labelled R5-A5); chase share 1.433 x 0.940 | net +4.40 (L2-tiled) .. +1.46 (L3 streams); construction floor 13.30 against the 7.22 reopen test | -3.7..-6.6 | VM overstates it | STOP, robust; the reopen test fails at i9 stream prices |
| **R1 oracle-price-list allowance** (Runs->Output; A_max 133.70 / A_10 72.01 = 8.83 / 4.76 ns per run) | any per-run random table 8r: 438 / 1406; any per-row table 4n: 3,516 | per-run: L3. Per-row: beyond the 2 MiB share on 233/233 blocks, so DRAM (VM: L2 / L2-L3) | one mlp_open_l3 4.45 = 50% of A_max, 94% of A_10; one dependent rand_hop_l3 21.27 = 241% / 447%; one 4-lane DRAM line chase 46.55 = 527% / 979% | allowance unchanged (a budget) | - | **VM understates per-run acquisitions by about 3.6x** (VM K=8 at 1 MiB 1.25 ns vs i9 4.45). A copy consumer has fewer L3 sources (2.9 ms) than Open's chase L3 tier (17.85 ms) | Acquisition side robust: any random per-run access eats 50-94% of the allowance. The consumer side is the one reversal channel (Verdict) |

### Per-mechanism derivations (beyond the table)
- **P8-SIMD K-T.**
  - W2 co-residency (R4 S2): 10 of 116 id-order block pairs exceed 224 KiB and 2 exceed 256 KiB. The L2-miss
    share is 0.06-0.56% of lane-steps (0.96% for the worst pairing), i.e. +0.02..+0.35 ms (s6).
  - Compulsory table lines missed once at L3-MLP: 338,853 lines x 3.12 = +1.06 ms upper bound. This is zero if
    the table is built and walked per block in L2.
  - The Mv32 32 B layout would stay at 99% L2 per block (s6), but W2 pairs of Mv32 tables exceed L2 on most
    blocks. On the i9 the 16 B SoA layout is the right one.
- **P10-SIMD K-T** (new composition: R4's gather-free lane-step tiers applied to P10's exact counts).
  - Counts: 4,961,365 own lookups against P8's 11,613,622 lane-steps.
  - Per-band control: R4 refill plus a reuse search of 1 / 2 / 3 ns (F/M/R).
  - Path-cache stores: 0.10 / 0.25 / 0.50 ns per own lookup.
  - Serial component starts: R4 seeds, plus the reuse lost at each seed: 8.59 extra lookups per seeded band.
    At R the 1.65x lane-idle alternative is cheaper (7.55 ms, against 9.65 for seeds).
  - P10.2 realisation: band starts cost 15-20 ns on the VM, scaled by the container's Open ratio 0.734-0.854
    (prices.md s6). The VM is used only to raise cost here. This gives 11.0-17.1 ns per band, against the
    tier's 8.06 at M.
  - Residency is neutral: the same SoA table as P8, and the path caches are sequential.
  - The P10 family floor still applies. M-realised is 42-49 ns per band against Open's 57.8 (47.84 ms /
    827,858). This is a constant-factor gain, not a structural one.
- **Lazy claims.**
  - The DRAM scratch fails the wall check: scratch write n x4 x 0.062 + read x 0.0303 + Open's output
    write = 52.0 + 25.4 + 52.0 = **129.4 ms x4**, above Open's 107.15 ms x4 pf wall and the 83.88 target.
    Charged as CPU at the 10T column, it is 0.3069 x n = 64.4 ms x1, not R1's 6.44.
  - An on-chip scratch must be L3-resident (10 x 1.28 MB = 12.8 MB of the 20 MiB L3), or L2-windowed: emission
    trails each lane by a window of at most about 21 KiB per lane (12 lanes x window <= 256 KiB). That design
    is unpriced.
  - The L3 bracket adds 0..2.35 ms. A latency-bound derivation (21.27 ns / 16 line-fill buffers) would add
    9.0 ms. This is labelled risk, not a row.
  - Skipped twins: -0.64 ms (an upper bound on the correction: the factor is applied to the whole chase price).
- **C-thin forest DP.**
  - Selection is 4.91 ms held, at (0.282 + 2.85 + 2.85) per gated group. That implies about 0.82M gated groups
    x1.
  - Even the most favourable i9 pricing (lookup 1.77, MLP DP read with 35% L3) gives only 7.30.
  - Honest i9 lookups (16-ary 4 x mlp_open_l1 + 1 = 3.68, R4 seeds row; rank_wavefront_op 5.2, i9p:5096) give
    5.73 to -1.73.
- **V5-D.**
  - The saved member link reads (4,437,080) are 0.900x the average visit: -0.71 ms direct, -0.64 ms pf.
  - A group-order pre-pass moves each of its 3,481,155 link steps from h to
    (1 - s) x 1.33 + s x 4.45, with s = 0.425-0.497: +3.66..+4.44 ms direct. A dependent group-order walk would cost
    about 38 ms.
- **Skip-wiring.**
  - The saving per removed literal row is 1.121 + 1.433 x 0.940 = 2.468 ns, against R1's optimistic 2.554
    (5,980,130 rows: 14.76 ms, not 15.27).
  - L3 streams cost Q read + J_side write, 12,099,848 x 6 B x (0.03 - 0.006) = +1.74 ms, and valid J_side
    reads, 9,986,118 x 4 B x 0.03 = +1.20 ms.

## Exactness
- **Nothing here changes any mechanism's output semantics.** Each mechanism keeps its frozen exactness record:
  - P8 / P10 / prb: native 233/233 equal to Open plus CRC (P8, P10).
  - V5-D: CONFIRMED under A1 (R1 check).
  - C-thin: the prefix law and forest-DP certificates (R4).
  - Tower: CONFIRMED, with the R2 check's malformed-input chain-cycle exit, a fix of about 0 ms, still owed.
  - Lazy claims and skip-wiring: as their rounds state.
- **P10-SIMD K-T** is a re-implementation of P10's exact counts. It must keep P10's restart rule: the reuse test
  on ORIGINAL piece ends plus one forward scan from the cached piece at restart. Without it, wiring panics on
  block 1 (P10). Lockstep lanes do not change any lane's sequence of piece lookups, so the K-T form computes
  the same bands. It is not built.
- **Periodic, primary, RLE1, CRC.** These are unchanged. The R1 periodicity wrapper runs first: 0 of 233 periodic
  blocks, and the reduced block is priced identically. The primary row and the malformed-origPtr check are as in
  each base ledger. RLE1 seams and CRC sit in settle (settle_l1_byte, fused in L1 tiles), which is
  residency-neutral.
- **Necessary output bytes** enter as the 52.0 ms x4 wall stream in the lazy-claim wall check. Any mechanism that
  spills its output to a separate pass pays rle1_unfused_byte 0.25 (i9p:5227).
- **Counting oracles.** s4 uses sa, lcp and T only as analysis oracles, to classify visits (twin, long repeat,
  literal). The tour itself uses the captured D-ranks and links. s1, s3, s5, s6 and s7 are arithmetic.
- **Counterexample to an unlabelled premise.** R1 orbit-ruling's "DRAM scratch at 0.0307 ns/B" is a 10T wall
  price used as CPU. Its honest CPU form is 0.3069 per B, and its wall form fails the bandwidth check above.

## Counts
- **Blocks.**
  - s1, s5, s6 and s7: all 233 Open blocks (arithmetic over block-costs.tsv and R2 all233.*.jsonl).
  - s3: the P10 cachegrind 12 (1 2 3 5 7 9 11 12 13 15 17 19).
  - s4: 1 69 148 204 (fit) and 235 297 375 429 (held-out by B.split()), m = 847,968; one script, 4.4 s.
- **x1 counts used.**

  | quantity | x1 |
  |---|---:|
  | m | 26,567,581 |
  | n | 209,697,662 |
  | r | 15,141,602 |
  | bands | 827,858 |
  | P8 lookups | 12,072,613 |
  | R4 lane-steps | 11,613,622 |
  | P10 own lookups | 4,961,365 |
  | balanced pieces | 1,355,411 |
  | tower events | 6,040,140 |
  | lazy walked steps | 19,606,875 |
  | lazy skipped | 6,960,706 |
  | V5-D pre-pass link steps | 3,481,155 |
  | V5-D saved link reads | 4,437,080 |
  | skip-wiring removed rows | 5,980,130 |
  | thin runs | 3,534,847 |

- **Raw outputs** (all in rounds/R5/i9-residency-repricing/):
  - s1_tables.out: table sizes and residency counts;
  - s2_open_scaling.out: within-Open stage ratios;
  - s3_cachegrind_calib.out: line model against P10 cachegrind;
  - s4_tour_tiers.jsonl and s4_pool.out: class tier census;
  - s5_price.out: draft ledger, superseded by s7 where they differ: its M7 double-applied the reuse factor and
    its P8 walk-C/D gather model is superseded by R4's K-G;
  - s6_pairs_p10.out: W2 pairs, residency shares, P10-SIMD composition;
  - s7_final.out: the final ledger.

## Charged budget
Every price below is an i9p row cited in map/prices.md s4 (10T), unless marked.

| op | count x1 | price (row) | ms |
|---|---:|---|---:|
| P8/P10 K-T W2 L2 misses | 0.06-0.96% of 11.6M / 4.96M lane-steps | +3.12 (mlp_open_l3 - mlp_open_l2) | +0.02..+0.35 / +0.01..+0.15 |
| compulsory piece-table lines | 338,853 lines | +3.12 | +0..+1.06 (R5-A1) |
| P10-SIMD own lookups | 4,961,365 | 1.351 / 1.858 / 2.342 (R4 F/M/R lane-step incl. drain) | 6.70 / 9.22 / 11.62 |
| P10-SIMD per-band control | 827,858 | 5.65 / 8.06 / 10.48 (R4 refill + 1.0-1.5 branch_miss + reuse 1-3 ns); realised 11.0-17.1 (R5-A3) | 4.68 / 6.67 / 8.67; realised 9.11-14.14 |
| P10-SIMD path-cache stores | 4,961,365 | 0.10 / 0.25 / 0.50 (R5-A2) | 0.50 / 1.24 / 2.48 |
| P10-SIMD table + balancing + component starts | | R4 rows | 8.14 / 11.16 / 14.41 |
| P10-SIMD records, words, LONG; margins + byte log | | R4 rows | 1.45 / 1.45 / 4.90; 0.59 |
| P10-SIMD seeds (or 1.65x lane idle at R) | 34k / 99k / 272k | R4 seed rows + 8.59 lookups each | 0.52 / 1.95 / 9.65 (idle 7.55) |
| prb exposed table misses | 1,030,811 | 3.12 (MLP) / 8.05 (1T dependent) / 17.36 (10T dependent) | +3.22 / +8.30 / +17.89 |
| tower stream residency (61 blocks, ~15% L3) | 0.293 x 6.04M events | +3.12 | +0..+0.83 |
| lazy scratch on-chip memcpy | n = 209.7M | 0.017 (chunk32, i9p:4989) .. 0.0282 (seq_memcpy_dram 1T, i9p:4897; R5-A4) | +0..+2.35 over R1's 3.56 |
| lazy DRAM scratch, wall | 4n | 0.062 write + 0.0303 read (i9p:4889, 4881; prices.md s0) | 77.4 ms x4 wall on top of the output's 52.0: void |
| lazy twin-tier correction | 6,960,706 | 1.433 x (1 - 0.936) | -0.64 (value) |
| lazy c_t (R4 tiers) | 19,606,875 | 0 / 0.179 / 0.359 | 0 / 3.51 / 7.04 |
| V5-D member-tier correction | 4,437,080 | h x (1 - 0.900) | -0.71 direct / -0.64 pf (value) |
| V5-D group-order pre-pass | 3,481,155 | (1 - s) 1.33 + s 4.45 - h, s = 0.425-0.497 | +3.66..+4.44 direct |
| C-thin forest selection | ~0.82M gated groups | lookup 1.77 / 3.68 / 5.2 + DP read 2.42 / 2.42 / 10.0 (+ merge 0.282) | 3.67 / 5.24 / 12.70 against 4.91 |
| skip-wiring literal saving | 5,980,130 | 1.121 + 1.433 x 0.940 | 14.76 (R1 15.27) |
| skip-wiring L3 streams | 12.1M rows x 6 B; 9.99M x 4 B | 0.03 - 0.006 per B (R5-A5) | +1.74; +1.20 |
| oracle allowance per run | 15,141,602 | 4.45 / 21.27 / 46.55 per access | 67.4 / 322 / 705 against A_max 133.70 |

**P9/P10 realisation applied.**
- Every interval-walk event is priced at R4's realised lane-step tiers, never at a bare MLP hop.
- Every band record is priced at R4/P10 per-band rows, plus the P10.2-realised band control (11.0-17.1 ns) for
  the P10-SIMD M line.
- The prb line uses the VM paired ratio 1.32-1.40 only as a reject-only floor.

**Conditional allowances (labelled):**
- **R4 S1-S6** stand as R4 labels them. S1/S2 residency is now verified (W1 100% L2; W2 at most 0.35 ms).
- **R5-A1:** compulsory table-line misses are 0 if build and walk are fused per block.
- **R5-A2:** P10 path caches with K-T lanes at 0.10-0.50 ns per own lookup (one scalar store each). Unmeasured.
- **R5-A3:** P10.2's VM band-control cost, converted with Open's container ratio 0.734-0.854. Used only to raise
  cost.
- **R5-A4:** the L3-resident scratch bracket [0.017, 0.0282] ns/B. There is no L3 stream row; risk 0.06.
- **R5-A5:** L3 stream at 0.03 ns/B for Q / J_side, between seq_read_l1l2 0.006 and the R1 upper 0.06.
- **R5-A6:** s4 class factors are ratios from a 12-lane tour model, applied to the whole chase price.
- **R5-A7:** the uniform-random L2 model, hit = min(1, C_eff / S), with C_eff 224-256 KiB.
- **Base-ledger allowances:** V5-D A1 (free parse), R2 A1-A4 and R1 c_t keep their labels.

## Verdict
- **P8-SIMD K-T: CONDITIONAL**, unchanged (F 29.9-31.3 / M 40.2-41.6 / R 57.4-58.8 against 39.79). Its
  residency premises hold on the i9. A gather-based form is STOP on the i9 (GDS).
- **P10 prb scalar: STOP, robust and strengthened.** The VM understates it by 3.2-17.9 ms relative to Open.
- **P10-SIMD: STOP in the principal's gather form** on the i9. **The K-T form is CONDITIONAL at 0.9-1.6 bars
  (M-realised 34.7-40.8)**, the best construction candidate on the i9. It needs S1-S5 and R5-A1 to R5-A3, and
  per-band control of at most ~15 ns realised.
- **R2 tower: STOP (R4)**, unchanged. The A1 residency premise is verified, so the i9 neither rescues nor
  sinks it.
- **R1 lazy claims: STOP-leaning on the i9.** The DRAM variant is STOP (wall bandwidth). It reopens only with an
  L2-windowed scratch plus c_t <= 0.24 ns (<= 0.12 ns with an L3 scratch at the 0.0282 bracket).
- **R1 C-thin: STOP, robust.** Its best i9 pricing is 7.30 < 8.05.
- **R1 V5-D: STOP on both routes.** Direct is -0.08 even with a chase-order pre-pass and free A1.
- **R1 skip-wiring: STOP, robust.** The net is at most +4.40.
- **R1 oracle-price-list:** the allowance is unchanged. Acquisition bodies with random per-run or per-row tables are
  STOP-robust on the i9.

**Overall: which VM rejections are robust, and which might reverse.**
- **Robust, and strengthened on the i9.** Three kinds of rejection hold:
  - mechanisms whose random tables are L3- or DRAM-class on the i9 but L2 on the VM: C-thin, V5-D, lazy
    claims, per-run and per-row acquisitions;
  - mechanisms whose misses are dependent where Open's are streams: P9 scalar, P10 prb (C3);
  - mechanisms that use vpgatherdd: the P9.3 walk16 and the P10 gather form (C5).

  For each of these the VM overstates the mechanism relative to Open.
- **Neutral.** Mechanisms with L2-class tables (the P8/P10 K-T SoA at 95 KiB, the tower at 125 KiB): the VM and
  the i9 agree on residency, and the corrections are at most 1.4 ms.
- **Might reverse.** A VM rejection of a chase-region replacement (Links->Output, ThinQ+Bands->Output,
  Runs->Output) whose own working set is L1/L2-resident on the i9. Open's chase pays an i9-only residency premium
  of 12.52 ms x1 (1.55 bars; 48% of the chase price) that a 2 MiB-L2 VM does not show. A VM paired ratio
  therefore overstates such a body's i9 cost relative to Open's chase by up to the chase/construction scaling gap
  (0.885 / 0.48 = 1.8x on the reference stage table).
  - **None of the eight live mechanisms is of this type.** Each removes the cheaper visits (C4) and adds
    L3-class tables or streams.
  - That premium, 12.5 ms gross and bounded, is the one i9-specific opening. It is open to any construction that
    keeps the chase's link reads within 256 KiB per lane group.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R5/i9-residency-repricing
python3 s1_tables.py > s1_tables.out                 # table sizes, 233 blocks (arithmetic)
python3 s2_open_scaling.py > s2_open_scaling.out     # within-Open VM->i9 stage ratios
python3 s3_cachegrind_calib.py > s3_cachegrind_calib.out   # line model vs P10 cachegrind (12 blocks)
timeout 170 python3 s4_tour_tiers.py 1 69 148 204 235 297 375 429 > s4_tour_tiers.jsonl   # ~5 s
python3 s4_pool.py s4_tour_tiers.jsonl > s4_pool.out # class factors
python3 s5_price.py > s5_price.out                   # draft ledger (superseded where s7 differs)
python3 s6_pairs_p10.py > s6_pairs_p10.out           # W2 pairs, residency shares, P10-SIMD composition
python3 s7_final.py > s7_final.out                   # final ledger
```
