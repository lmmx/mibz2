# Registration: acquisition by composition along the context tree

**Investigation:** `permutation-product-discovery--derived-text-composition-acquisition`
(mechanism `derived-text-composition-build`), derived-BWT campaign lead 4
([opportunities](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md)).
Frozen before any data is produced, on base `origin/master` `ee1c8875`.

## Question

The composition theorem `D_v ∘ D_w = D_{η(v)w}`
([derivation-composition-and-branching](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md) §2, §5)
says a deep context's derived column can be built from a shallower derived column instead of
from `L`, provided the shallower level keeps its spelling. The campaign asks whether each level
of the context tree is cheaper to build than the last, so that building a deep column through a
chain of derivations costs materially less than building it directly from `L`.

The depth-one STOP
([receipt](../../../frontier/atlas/products/2026-12-06-depth-one-routing-acquisition.md), Q5)
priced only one intermediate, the single-letter section `C = I(u[0])`, for trigram targets,
with intermediate merging either absent or routing-only (no word labels): factored
`L → C → W` was `0.9467×` direct in `E_sub` and `0.8225×` in `E_hop`. Not yet priced, and asked
here:

1. **Deeper chains:** every prefix level `L → I(u[..1]) → I(u[..2]) → … → I(u)`, and the bigram
   intermediate `L → I(u[..2]) → I(u)`, for targets of depth `d ∈ {3, 4, 6, 8}`.
2. **Word-labelled intermediate merging:** between levels, merge adjacent slope-`+1` bands only
   when they emit the same word. This is the merge a derived column legitimately has (its runs are
   maximal equal-word slope-1 pieces); routing-only merging is reported as a lower bound that a
   derived-column constructor cannot use.
3. **Where the cost sits:** per-level steps, per-level eliminated-band counts (each elimination
   costs at least one substitution) and the share of the whole chain spent on its first level,
   which no chain starting from `L` avoids.

## Contract

- Rows, order, first-return destinations and emitted words of the target section `I(u)` exactly
  as in the derived-BWT theorem. Every final band set is checked row for row against an
  independent direct walk of `LF` (destination and a 61-bit polynomial hash of the emitted word,
  over `GF(2^61 − 1)`) on every block and target. Any mismatch voids the run.
- Band elimination exactly as the depth-one probe's frozen model (`E_sub` one-pass backward
  substitution in increasing source order, `E_hop` frontier hop composition; code copied
  verbatim apart from carrying a word label on each band). The labelled final band count of the
  top trigram, after maximal equal-word merging, must reproduce `Σ r_D = 741,399` (E0).
- Targets per block: `u_d` = the `d`-gram with the widest F-interval, tie to smallest `lo`, for
  `d ∈ {3, 4, 6, 8}`; `u_3` is the depth-one probe's top trigram (E0: `Σ k = 2,831,933`).
  A level whose interval equals its parent's is skipped (no work).
- Strategies per target: `direct` (`L → I(u)`), `letter` (`L → I(u[0]) → I(u)`), `bigram`
  (`L → I(u[..2]) → I(u)`, `d ≥ 3`), `chain` (all prefix levels). Merge policies between levels:
  `raw` (none), `word` (equal-word merge; the valid one), `route` (unlabelled merge; bound only).
  Each level is priced in `E_sub` and `E_hop`; `best` takes the per-level minimum, an achievable
  mixed constructor.

## Corpus and split

`wikidata.bz2` rebuilt from `origin/bench-data` via `bench/wikidata.py`, SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; held-out = the last 116 of
233 Open-admitted blocks (byte-identical admission to `depth-one-routing-acquisition`). E0 must
reproduce `Σ n = 104,398,845`, `Σ k = 2,831,933`, `Σ r_D = 741,399`, `Σ r(L) = 7,508,693`.

## Decision rules (frozen)

Sums over the 116 held-out blocks, valid policies only (`raw` or `word`).

- **D1 (composition pays as an acquisition lever, trigram target):** PASS iff some strategy's
  `best` steps for `u_3` are `≤ 0.50 ×` `direct`'s `best` steps. The constructors in hand sit at
  about `2.5×` four-lane Open with elimination about 70% of construction, so a smaller saving
  cannot bring a band-elimination constructor near parity. Otherwise: scoped STOP for
  composition-order band elimination of a single derived column from `L`.
- **D2 (each level cheaper than the last):** for `chain`/`word`/`best`, report the share of
  blocks in which per-level steps strictly decrease from the first level on. The campaign's
  hypothesis holds on this corpus iff that share is `≥ 90%` for every depth. Descriptive only;
  it does not override D1.
- **D3 (depth):** the same ratio as D1 at `d ∈ {4, 6, 8}`. A depth at `≤ 0.50×` is recorded as a
  conditional opportunity for deep-context consumers, not as a PASS for the trigram consumer.
- **First-level share:** report `E(L → first level) / E(direct)`; it bounds from below every
  chain through that first level.

## Budget

Three active hours, this container only. Operation counts only: no timings, no workstation
runs, no spend, no launches, no `src/` or `frontier/atlas/catalog.json` changes.

## Deliverables

Standalone `#![forbid(unsafe_code)]` crate (public `mibz2` API only) and append-only
`INVESTIGATION.md`, raw per-block TSV and `data/SHA256SUMS` here; receipt
`frontier/atlas/products/2026-12-06-derived-text-composition-acquisition.md`; delta; a
`dead-ends.tsv` row if D1 is a STOP.
