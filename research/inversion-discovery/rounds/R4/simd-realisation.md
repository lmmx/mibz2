# R4 simd-realisation: realistic AVX2 prices for the CONDITIONAL interval-walk constructions

Status: CHECKPOINT 0 (skeleton, 2026-12-24). Build-free; Python 3 + numpy on captures; oracles sa/isa/T for counting only.
Raw outputs and scripts: research/inversion-discovery/rounds/R4/simd-realisation/.

## Question
Three constructions are CONDITIONAL on a per-event price near one MLP hop:
(a) P8 forward band simulation (12,072,613 dependent piece lookups x1; scalar STOP at VM, P9),
(b) R2 cut-orbit-bands (6,040,140 compressed events at 1.33 ns; allowances A1-A4),
(c) R1 orbit-ruling-sets lazy-claim (<= 0.28 ns per walked step).
P9: VM pure MLP hop 0.5-0.9 ns at 128-256 KiB, but a realised scalar interval-walk step >= 7.9 ns.
For each: derive the minimal AVX2 (no AVX-512) kernel, count uops per event, price it from map/prices.md rows
with explicit throughput assumptions, and for P8 count the balancing (Nishimoto-Tabei splits) needed for a
branchless fixed window. Does any survive by >= 1 bar (8.05 ms) against its hole budget?

## Plan
1. Read P8/P9, R2 cut-orbit-bands, R1 orbit-ruling-sets (+check); extract per-event work of each kernel.
2. AVX2 uop model: vpgatherdd (8 lanes) uop/throughput figures, compares, blends, movemask, compaction (lane refill),
   byte emission, margin min. Price from map/prices.md rows only (chase_k8_gather 0.951/row s5, rand_hop_mlp_open_l1/l2,
   branch_miss, word_copy_le16); state throughput assumption explicitly.
3. P8 balancing in numpy on fresh blocks (fit + held-out): build F-piece move structure, balance (split sources
   so every target piece receives < 2 or <= k source starts), count new pieces and cascade rounds; window width.
4. Charged budget per mechanism vs hole budgets: P8 and R2 vs Strips->Bands 39.79 pf (replaced 47.84);
   lazy-claim vs Links->Output (c_t break-even 0.28 / 0.13 ns per walked step).
5. Verdict per mechanism; replay.

## Mechanism or bound (exact)
(pending)

## Exactness
(pending)

## Counts
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
