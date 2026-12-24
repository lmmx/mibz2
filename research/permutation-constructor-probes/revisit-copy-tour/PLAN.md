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

## Stage 1 result (appended after the census, before any timing)

`census.tsv`, all 233 blocks; totals reproduce the cost map's n 209,697,662, m 26,567,581, strips
755,021 and LONG visits 1,708,133. `B_ret` 14,353,363 and `S_strip` 68,601,838, so
`H_min` = 82,955,201. The simulated single-lane tour makes 14,353,363 first visits and walks
68,631,147 strip rows after them, which meets the bound.

At 0.51 ns, `H_min` costs 42.31 ms against 62.35 allowed. **Stage 1 does not stop it.** At the
10T chase floor (0.93 ns) it would be 77.15 ms, and at the measured `par_fused` chase price
(1.433 ns) 118.9 ms, but the frozen rule names 0.51 ns.

## Stage 2 (registered here, before any body is timed)

Build the online tour as an exact single-lane safe-Rust body that reads only the last column and
`origPtr`. It keeps its own run records in F order, finds a row's run piece by a rank over a
bitmap of piece starts, finds a strip row's known class by the nearest class start at or below
it within its strip, and records every new class's extent by intersecting piece bounds after the
walk. Revisits copy earlier output and resume at the recorded exit plus the rank offset. Its
output must equal the block's text on all 233 blocks.

Time, on this 4-vCPU VM, one core, interleaved paired rounds (one warm-up, then 9 rounds):

- `t_body`: the body on the 233 last columns, output included.
- `t_open`: mibz2's own single-thread decode of the same 233 blocks, minus `t_front`, the
  scanner plus MTF on the same blocks (both timed in the same rounds).

Projected body cost = (t_body / (t_open - t_front)) x 195.25 ms, the `par_fused` x1 inverse
(Pass 1 through spell+check, `holes.py`). The body replaces the whole inverse, so it must save at
least the bar: **STOP** if the median projection exceeds 195.25 - 8.05 = 187.20 ms. One rescue
allowed, registered here before it is timed. This transfers a VM ratio to i9 prices, as #4010 did;
it is a screen, not an i9 measurement.

## Stage 2, v1 result and the one rescue (appended before the rescue is timed)

v1 (`body/`, nearest-start class lookup) is exact on all 233 blocks against an independent
psi walk: 16,508,573 first visits (bands that straddle two thin runs are split, so more than
`B_ret`), 86,391,586 walked rows, 10,059,008 band copies, 948,650 class copies.
`timing-v1.tsv`: body 6,831 to 9,958 ms against open 225 to 396 ms and front 96 to 155 ms.
That projects about 45 times the inverse it would replace. **v1 STOPs.**

The nearest-start lookup can scan a whole strip's words when its region is still unknown, so
the rescue removes that cost: **v2** writes the class id over every new class's rows (an n-entry
map, its fill timed) and tests `cid[z]` with one load. Everything else, the rule and the rounds
are unchanged. If v2 still projects above 187.20 ms the mechanism STOPs.

## Verdict (appended after v2 was timed)

v2 (`timing-v2.tsv`) is exact on all 233 blocks with the same counts as v1, and projects a
median 7,352 ms [4,893, 15,085] against 187.20 allowed: body / (open - front) 37.7 [25.1, 77.3].
**STOP** under the frozen rule, after the one rescue. No further body.
