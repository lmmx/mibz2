# R5 band-record-floor: a floor on per-band construction handling, and constructions with fewer or batched records

Status: SKELETON (2026-12-24, started ~17:58Z). Build-free. Scripts and raw outputs: `rounds/R5/band-record-floor/`.

## Question
P10: realised cost of every band-for-band construction is dominated by per-band handling (record, word copy,
1-3 branch exits), not lookups. (1) Rigorous scoped floor for constructions emitting one record per sealed band
(stores + word bytes + per-band control at cheapest catalogue prices, with/without branch exits); room left under
Strips->Bands 39.79 for a mechanism whose lookups were free? (2) Records per MAXIMAL band / per component with
sealing left to the consumer: what does chase/spell pay per visit to resolve the split; exact counts of visits that
cross a sealed boundary inside a maximal band. (3) Branch-free batched records (SIMD compaction of terminal masks,
fixed overlapping word stores into a tape with slack): implied per-band price at catalogue rows.

## Plan
1. Read Open's seal + wiring record formats (what a band record must contain for wiring/chase/spell).
2. Count on <= 8 blocks (fit + held-out): sealed bands, maximal bands, boundary classes (literal / bucket split /
   node split), word-length distribution of bands (store sizes), visits through split points.
3. Floor arithmetic at catalogue prices (map/prices.md rows), with and without branch exits.
4. Per-maximal-band records: consumer resolution cost; count of visits crossing sealed boundaries.
5. Batched branch-free emission: price per band from SIMD/store rows, P9/P10 realisation applied.
6. Verdict with scope.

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
