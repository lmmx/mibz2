# Constructor receipt: pull-form literal-pair patch and wiring-internal use of the monotonicity

- **Date:** 22 December 2026. **Claim:** `explore--psi-closure-decay`. **PR:** #3878.
- **Verdict:** **STOP** on both. No `src/` change, no i9 queue, release untouched.
- **Kind:** exploratory replica, VM core pinned (`taskset -c 1`), unpriced against the atlas; prices are ratio-anchored estimates, not i9 measurements.
- **Object:** [closure decay](../products/2026-12-22-closure-decay.md).
- **Evidence:** `research/explorations/psi-closure-decay/` (registered prediction `PREDICTION.md`, frozen partition `partition-frozen.tsv`, `lean/LiteralMonotone.lean`, `wirepatch/`, outputs, `REVIEW.md`); journal `docs/journal/2026-12-22-psi-closure-decay.md` sections 6 and 7.
- **Corpora:** Wikidata `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (233 Open blocks); distinct `cfa7f4a454f3a2080f240ef02a989baf57529113d2c02cba9c69e7afb1d92b00` (2,682 Open-shaped blocks of 3,532).

## 1. Pull-form literal-pair patch

Delete v = Psi(u) when u is a literal row with byte in A and v a literal row with byte in B (A and B disjoint, v not the start) and give u the edge to Psi(v) with a 2-byte word. The class of v is a band-level fact, so a bitset written while wiring B-byte buckets first replaces every class gather; the masked gather of `edges[v]` runs only for eligible lanes; the pair code is arithmetic (no minting).

- Exact: 233/233 Wikidata (699 tours) and 2,682/2,682 distinct Open-shaped blocks (8,046 tours).
- Cut: 19.79% (Wikidata), 17.75% (distinct).
- Wiring increment over replica wiring, i9-anchored: 0.242 and 0.196 ns per retained row (gate 0.325). Split: order and bitset build 0.088, classification 0.057, patch 0.097.
- Saving: chase about 0.275 (assumed to scale with hops) plus spelling about 0.107 (replica: 19.8% fewer codes, -4.9% on the clock; the non-default 4-literal fast path regresses 11% as its coverage falls 59.9% to 6.6%). Free ceiling 0.382 ns per row = 4.2 ms wall; net 1.5 ms (Wikidata) and 1.9 ms (distinct) against a registered 2 ms.
- Difference from #3869: static partition not dynamic target-state test, 2.09 candidates per removal not 3.04, `edges[v]` only for eligible lanes, no minting. The remaining cost is the B-first order and bitset build, 0.088 ns per row.

## 2. Wiring-internal use of the monotonicity

- Production S* wiring is `worker-kernel-stack` (Rank 7a `wire-branchless`), about 0.294 ns per row, 3.2 ms wall for the stage; the 0.453 used earlier is the pre-branchless price.
- The masked short-band tail re-derives Rank 7a (0.672× on Wikidata, 0.601× on distinct). A single contiguous widen per bucket costs 0.309× / 0.251× the replica, so at most 54-58% of S* wiring (about 1.8-1.9 ms wall) is removable by any wiring-internal layout, before W1's measured transfer loss (consumer 0.63× locally, full decode 1.003).
- Literal bands are already maximal (99.4% rank-contiguous); the rest of the band cost is non-literal rows, outside the lemma.

## Reopen only if

- a producer that holds the B-band extents makes the bitset free and the RLE metadata (`interval_rle::edited_length`, `rle_meta`) is handled for patched links, for contraction;
- a pair-code fast path in spelling or a measured hop-scaling chase changes the 0.382 saving, for contraction;
- (discharged) the replica's band mix is reconciled with production's sealed bands: the replica bucketed by the source F-byte, the shipped seal by the terminating byte, and production never coalesces literal continuations (journal §8). Replica band-share figures are replica-specific; row-level facts stand.

## 3. Band reconciliation (shipped 0.5.35)

Bands = live nodes (3,502.6 per Wikidata block) + terminating-byte bucket splits (50.5) = 3,553.0, 55.4% literal carrying 81.6% of rows. 918.4 bands per block (25.8%) are literal continuations the seal does not coalesce; merging them makes the shipped wiring kernel 13% cheaper (Wikidata) / 9% (distinct), 3.5–8 ns per removed band, about 0.3–0.55 ms wall gross. STOP. See `docs/journal/2026-12-22-psi-closure-decay.md` §8 and `research/explorations/psi-closure-decay/shipped-bands/`.
