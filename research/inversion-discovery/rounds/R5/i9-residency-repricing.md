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
