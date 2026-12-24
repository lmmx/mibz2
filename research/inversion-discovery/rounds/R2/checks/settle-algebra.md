# Check R2 settle-algebra (independent adversarial; build-free)

Status: IN PROGRESS 2026-12-24 (checkpoint 2). Checker scripts/outputs: rounds/R2/checks/settle-algebra/.

## Question
Refute or confirm R2 "settle-algebra" (word-level CRC/RLE1 settle on Open's tour; copy variant):
(1) exactness; (2) charging, recomputed counts on >= 3 blocks, cost vs the right budget.

## Findings so far (to be confirmed by scripts)
- PRIOR SAME-PREMISE RECORD NOT CITED: docs/journal/2026-12-20-astra-codesign.md C.10 "R1, settle clean word
  interiors" (STOP; docs/site/stages/settle.md levers table "Certified word interiors: Stopped"). It certified
  clean LONG words at seal and skipped the RLE1 comparisons on their aligned groups (CRC still folded). Measured
  (VM, paired, 117 training blocks, research/composition-probes/carried-facts/results/R1-ablate.tsv):
  visit-and-mark 835,689 visits +13.74 / +7.05 ms = 16.44 / 8.43 local ns per visit, consumer ratio 1.253 / 1.157;
  consulting marks in the fused loop +4.58 / +3.56 ms (5/5 losses); dictionary scan +1.68 / +0.96 ms for 4.93 M B.
  Reviewer: "The isolated dense-store price poorly models constructing sparse markers at real LONG exits."
  The candidate prices its marker (2-4 flips) + record at ~0.76 ns per kept visit with the same kind of
  dense-store / one-op proxy.
- PRECOMPUTE COUNT: Open's dictionary holds one entry per LONG band: 106,866 LONG bands, 10,244,526 dictionary
  bytes (C.10 / R1-kernel-default.txt), not 64,073 content-distinct words / 6,788,630 B (count.py dedups by
  content, which a decoder cannot do without hashing). P8 table per block: LONG bands 130/514/376/399/468/528
  for blocks 47/120/194/305/359/367 vs candidate distinct 84/302/256/263/279/316.
- SAVING BASIS: shipped settle cost is not linear in bytes; per-call finish (~70 ns/call, V2 = 9.5% of settle)
  and hit-path re-fold (V6 = 11.5%) are fixed/hit work (docs/journal/2026-12-19-hot-loop-chain-settle-crc.md).

## Plan (remaining)
1. Independent exactness harness (own CRC, own unrle per src/rle.rs::unrle_scalar, own word-level settle
   with tiles/sub-tiles/negative powers, chunk-mode masks), on: all-origPtr small BWT blocks, periodic,
   RLE1 adversaries, tiny tiles.
2. Recount on blocks 47, 120, 359 (+41, 387): kept, skippable/partial/folded chunks, gaps, seams, tiles,
   LONG bands vs content-distinct.
3. Re-price; verdict.
