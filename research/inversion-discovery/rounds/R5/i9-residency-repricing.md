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
