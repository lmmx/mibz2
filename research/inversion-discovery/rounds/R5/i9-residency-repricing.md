# R5 i9-residency-repricing (inventor; build-free; skeleton, in progress)

## Question
Screens so far mixed VM timings (Xeon, 48 KiB L1d, 2 MiB L2/core) with i9 primitive prices (i9: 32 KiB L1d,
256 KiB L2/core, 20 MiB L3 shared by 10 threads, AVX2 only). For every live CONDITIONAL/PROMISING mechanism
(P8-SIMD, P10 prefix reuse, R2 cut-orbit-bands, R1 orbit-ruling lazy claims, R1 Lyndon C-thin, R1
group-motion-lcp V5-D, R2 literal-streaks skip-wiring, R1 oracle-price-list allowance): list every
random-access table touched per event with its per-block size, decide i9 residency, map each access to a
cited price row, compare with Open's own tables for the same work, and give a corrected charged cost,
corrected margin vs the hole's bar, and the direction of the VM-to-i9 bias.

## Plan
1. Read the round files that define each mechanism (tables, record sizes, event counts).
2. Compute Open's per-block table sizes (links, codes, arena, tape, thin queues) from block-costs.tsv counts.
3. Compute each mechanism's per-block table sizes from the captures (<= 8 blocks/script, fit + held-out).
4. Residency model: L1 32 KiB, L2 256 KiB, L3 share ~2 MiB/thread (10 blocks in flight), DRAM.
5. Price every access with a cited row (map/prices.md s4, P9/P10 measurements); apply P9/P10 realisation.
6. Calibrate against P10 cachegrind (simulate_prb 76.6K vs Open elim+seal 65.6K L2 misses, 12 blocks).
7. One table + verdict per mechanism + overall robustness statement.

## Working notes (checkpoint 1)
- Open's arena node is 16 B (`NarrowArena`, 4 x u32; BM8 uses it: src/open/endpoint/out_scratch_flat.rs:2187-2236,
  :1887). Links u32, queues u16, tour codes u16 (map/open-structure.md 1.2, 1.6-1.8).
- P10 cachegrind used the first 12 Open blocks (lane.rs:2036-2050 `take(limit)`): ids 1 2 3 5 7 9 11 12 13 15 17 19.
- Per-block mechanism counts come from existing censuses (arithmetic only): R2 tower all233.*.jsonl (n_strips,
  n_roots -> P8 pieces = strips + roots = 1,272,957 x1, band_word_bytes = P8 lookups, r, n_comp, distinct_long_bytes).
- Price framework: CPU prices at the 10T column for random/compute work; DRAM streaming checked at wall level
  (prices.md s0: output write 52.0 ms x4 wall at 0.062 ns/B vs 83.88 target), CPU part of a stream at hot prices.
- i9 gather evidence: chase_k8_gather (vpgatherdd) 0.951 ns/row vs chase_k4 0.450 ns/row on the same small set
  (prices.md s5, physical i9): an 8-lane gather chase costs 2.1x a scalar 4-lane chase per row on the i9.

## Findings so far (checkpoint 2)
- s1 (all 233, arithmetic): Open elimination live set (16 B arena nodes + tape) median 272 KiB, > 256 KiB on 144
  blocks; Open links 398 KiB median (> 256 KiB on 232); P8 SoA table 95 KiB median (max 147); Mv32 190 KiB (max 293;
  + streams > 256 KiB on 183 blocks); tower tables 125 KiB (max 228); per-run table 8 B x r 438 KiB median; lazy-claim
  scratch 879 KiB, emission live set 1.76 MB.
- s2 (within-Open calibration): VM->i9 1T stage ratio: chase 0.772 vs arena 0.350, elimination 0.451, seal 0.431,
  pass1 0.493. The chase is the only stage with an L3-class random table on the i9, and its 15.1% L3 tier
  (calibrate_i9.py:901-904: 0.151 x 4.05 of 1.246 ns) explains the 1.8x anomaly exactly. Open's construction
  shows no residency penalty: its i9-geometry L2 misses are hidden.
- s3 (P10 cachegrind calibration): line model Open elim+seal 75.1K (67% write streams) vs measured 65.6K; prb
  61.1K + 15.5K capacity excess = 76.6K, 69% random table reads (4.4K/block).
- s4 (tour tier census, 8 blocks, 12-lane model): removed-visit classes are cheaper than average on the i9:
  twins 0.936x, long repeats (V5-D proxy) 0.900x, literal thin-run 0.940x, rest 1.071x.
- GDS: primitive-catalogue.json arm chase_k8_gather (0.951 ns/row, evidence c7772c12): "slower than scalar K=4 on
  GDS-mitigated CPUs". The i9 gather path is mitigated; the VM is not.

## Mechanism or bound (exact)
(pending)

## Exactness
(pending)

## Counts
(pending; raw outputs in rounds/R5/i9-residency-repricing/)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
