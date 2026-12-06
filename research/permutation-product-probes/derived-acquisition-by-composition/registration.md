# Registration: acquiring deep derived columns by composition along the context tree

Frozen on 6 December 2026 on `origin/master` `ee1c887537`, before any code, census or data.
Investigation `permutation-product-discovery--derived-acquisition-by-composition`, mechanism
`derived-text-composition-acquisition`. Campaign lead 4
([derived-bwt-campaign-opportunities](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md)).

Exact operation counts and exactness checks only: no timings, no `src/` changes, no catalogue row,
no workstation queue or spending change.

## Premises (not re-proved)

- Composition `D_v∘D_w = D_{η(v)w}` and the child-inside-a-return-word proposition
  ([derivation-composition-and-branching](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md) §§2, 5):
  for nested context sections `I(u) ⊂ I(w)`, first return to `I(u)` through `D_w(T)` equals first
  return in `T`. In band space this is the Schur-complement closure checked in
  [depth-one-routing-acquisition](../depth-one-routing-acquisition/registration.md) (Theorem 3).
- That investigation's exact band-elimination model (`E_sub`, the dual of `v4d`'s endpoint
  elimination; `E_hop`, frontier hop-composition) and its held-out admission (116 Open-admitted
  Wikidata blocks, `Σn = 104,398,845`, `Σr(L) = 7,508,693`). Its Q5 priced exactly one factoring,
  `L → I(c) → I(top trigram)` (first letter, then trigram): `E_sub` 0.9467× direct, `E_hop`
  0.8225×, and amortisation over `K` trigrams sharing the first letter.

## Distinct question

Lead 4 asks whether a deep context's column is cheaper to acquire from a shallow derived text than
from `L`, and whether each level of the context tree is cheaper than the last. Q5 above tested one
two-level factoring to depth 3. This take prices **multi-level chains along the context tree to
depth 8**, **every intermediate depth as the first level**, **per-level cost decay**, and
**amortisation over a whole trie of targets with different first letters**. In band space a chain
is an elimination *ordering* (outer complement first, as in nested dissection); the question is
whether that ordering reduces fill (piece substitutions) relative to eliminating the whole
complement of the deep target in row order.

## Definitions (frozen)

Per block, with `L`, stable `LF`, and initial labelled bands = the `r(L)` runs of `L`:

- `E(S → T)`: steps of `eliminate_sub` (primary) and `eliminate_hop` (secondary), code copied
  verbatim from `depth-one-routing-acquisition/src/main.rs`, on the current labelled band partition
  of `S`, target the single interval `T ⊂ S`, result compacted to local coordinates. Labelled
  bands only (no unlabelled merging): the derived column with its words is the product.
- **Path:** `u_8` = the widest context of length 8 (largest `|I(u)|`, ties by smallest `lo`) among
  contexts occurring in the cyclic text; `u_d` = its length-`d` prefix, `d = 1..8`, so
  `I(u_8) ⊂ … ⊂ I(u_1)`.
- **Arms for target depth `D ∈ {4, 8}`** (all costs summed over the 116 blocks):
  - `direct(D)` = `E(L → I(u_D))`;
  - `via(j, D)` = `E(L → I(u_j)) + E(I(u_j) → I(u_D))` for every `j = 1..D−1`;
  - `chain(D)` = `Σ_{d=1..D} E(I(u_{d−1}) → I(u_d))` with `I(u_0) = L` (**primary arm**);
  - `doubling(8)` = levels `1, 2, 4, 8`.
- **Per-level cost** `ℓ_d = E(I(u_{d−1}) → I(u_d))` in `chain(8)`; intermediate band counts
  `r_d = r(L_{u_d})`; peak live bands per arm (memory proxy).
- **Tree:** the `K = 16` widest distinct 4-gram contexts of the block (any first letters; ties by
  smallest `lo`), and the trie of their prefixes. `tree(16)` = `Σ` over trie nodes of
  `E(parent → node)` with root `L`; `direct_sum(16)` = `Σ_j E(L → I(t_j))`;
  `first_letter(16)` = Q5-style factoring through each needed first letter once,
  `Σ_c E(L → I(c)) + Σ_j E(I(c_j) → I(t_j))`.
- Uncharged and stated as such (as in the premise): discovering the context intervals `I(u)`
  themselves (here from an exact suffix order) and spelling `η`.

## Exactness (gate E)

Every product band partition (each `I(u_d)` in every arm, each tree node) is checked row for row
against the brute-force first return of `LF` to that interval. E0: reproduce `116` blocks,
`Σn = 104,398,845`, `Σr(L) = 7,508,693`. Any mismatch halts metrics.

## Decision rules (frozen, primary metric `E_sub`, `E_hop` reported alongside)

- **D1 (single deep target):** composition acquires a deep column more cheaply iff
  `Σ chain(8) ≤ 0.90 × Σ direct(8)`. Reported likewise for `D = 4` and for every `via(j, 8)`;
  the best `via`/`doubling` arm is reported as secondary (selected after data, so not a verdict).
- **D2 (geometric levels):** "each level cheaper than the last" holds iff
  `Σ ℓ_d ≤ 0.5 × Σ ℓ_{d−1}` for every `d = 2..8`. Otherwise report the first-level share
  `Σ ℓ_1 / Σ chain(8)` and where the decay stops.
- **D3 (tree amortisation):** `Σ tree(16) ≤ 0.50 × Σ direct_sum(16)`; also compared with
  `first_letter(16)`.
- **Acquisition gap context (no verdict):** every arm is also expressed per `n`, against the full
  cycle walk (`1.00 n`) and the `v4d` direct trigram elimination (`11,996,922` steps). A count
  below `n` is not a time below decode; the campaign's binding gap is measured time, which this
  take does not measure.

If D1 fails, the conclusion is scoped: composition does not reduce single-target acquisition in
the band-elimination model, and the first level carries the cost. That names the first derived
column (from upstream decoder structure) as the remaining obstruction, the open item in the
composition note §3.

## Budget and deliverables

3 active hours in this container; held-out corpus `wikidata.bz2` rebuilt from `origin/bench-data`
`a0692452` (SHA-256 `82f65ace…9915`); last 116 of 233 Open-admitted blocks. Deliverables: a
`#![forbid(unsafe_code)]` probe crate here (public `mibz2` API only), append-only `INVESTIGATION.md`,
raw per-block TSV with `data/SHA256SUMS`, an Atlas product receipt in `frontier/atlas/products/`,
and a delta.
