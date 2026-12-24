# Plan (frozen before the 233-block census)

Investigation `permutation-constructor-golf--revisit-copy-tour`, mechanism
`first-visit-band-discovery-output-copy`. Frozen at the commit that adds this file.

## Question

Open builds the whole first-return map (Pass-1 strips, arena, elimination, seal) before the tour
can emit a byte. An **online** alternative starts the tour at the primary row with only the run
table. On the first visit to a band it walks the band's word through the strips, recording the
band and its extent on the way. Every later visit to a known band, or to a strip row whose
remaining path is already known, becomes a copy of earlier output with an affine rank resume.
Can that replace Pass-1 strips, arena, elimination and seal for a material charged gain?

## Exact contract

- Input: the last column's maximal runs and `origPtr`, as Open receives them.
- Output: the block's exact pre-RLE1 bytes, then the unchanged RLE1 and CRC.
- A copy is admissible only if it is exact and resumable. The source row and the target row
  must pass through the same run pieces at every step until the next retained row, so the exit
  rank is the source exit plus the row offset. This is the *itinerary class* of a row. Lean
  proves that classes are intervals and that the resume is a translation (`Itinerary.lean`).
- Retained rows and strips are Open's: runs wider than LIMIT = 16 are strips, cut at the primary.

## Counts (census, all 233 Open Wikidata blocks of `corpora/wikidata.bz2`)

- `B_ret`: itinerary classes among retained rows (bands, short and long).
- `S_strip`: itinerary classes among strip rows.
- `H_sim`: discovery hops of a single-lane exact online tour in text order (simulated).
- `D_flat`: bytes of distinct band words, all and over 16 bytes.

Every class must be walked once by the first walk that enters it, because no earlier output can
copy it. So `H_min = B_ret + S_strip` bounds every visit order and lane count from below.

## Decision rule

Credit the online tour with everything it could delete at the 0.5.35 `par_fused` x1 prices
from `holes.py`: arena 8.823, eliminate 29.351, seal 9.673 and wire 8.990 ms, plus Pass 1's strip
share: the ledger splits Pass 1 into 15.57 M thin runs x 0.86 ns and 755,021 strips x 12.1 ns,
so strips are 40.6% of 33.408 ms, 13.56 ms. Deleted G = 70.40 ms. Bar 8.052 ms. Visits, spelling, RLE1, CRC and fresh output are
charged as equal to Open's, which favours the candidate.

Charge only the discovery hops, at the most favourable measured hop price, the 1T chase floor
0.51 ns per dependent step (i9 planner floor). No price for lookups, band records, the
rank-to-band map, copy-source locality or lane duplication.

- **STOP** if `H_min x 0.51 ns > G - bar = 62.35 ms` x1.
- Otherwise build an exact single-lane safe-Rust body and time it against the shipped elimination
  on the VM, one rescue allowed. That stage is registered separately before any timing.

## Budget

Census and bound: 2 hours of one session. No i9 time, no `src/` change.
