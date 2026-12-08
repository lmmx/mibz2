# Registration: acquiring the needed first-letter columns through one union root

Frozen on 7 December 2026 on `origin/master` `42b7c1b8`, before any code, census or data.
Investigation `permutation-product-discovery--union-root-acquisition`, mechanism
`target-union-root-elimination-split`. It takes the next question that
[derived-acquisition-by-composition](../../../frontier/atlas/products/2026-12-06-derived-acquisition-by-composition.md)
left open: "a target-driven union root `A_U` (the first-letter sections the targets need,
`|U| ≈ 12`) eliminated once, then split, against the all-`σ` halving STOP (`1.24 n`)".

Exact operation counts and exactness checks only: no timings, no `src/` changes, no catalogue row,
no workstation queue or spending change.

## Premises (not re-proved)

- Schur-complement closure for alphabet subsets: for `V ⊆ U`, `A_U = ∪_{c∈U} I(c)`,
  `LF_{A_U}|_{A_V} = LF_{A_V}`
  ([depth-one-routing-acquisition](../depth-one-routing-acquisition/registration.md), Theorem 3,
  checked there on all 116 blocks). So any elimination order through nested unions yields the
  same first-return permutations; only the step count differs.
- The exact band-elimination model of that investigation: `E_sub` (one-pass backward
  substitution, primary) and `E_hop` (frontier hop-composition, secondary), engine copied verbatim
  (`src/engine.rs`, `src/open_core.rs`, byte-identical to
  `derived-acquisition-by-composition/src/` at `origin/master` `42b7c1b8`). Target sets are
  sorted lists of row intervals; the engine already accepts several intervals.
- Measured context. Separate per-letter eliminations of all `σ` letters cost `12.96 n` (`E_sub`);
  row-balanced labelled binary alphabet halving of all `σ` letters cost `1.2595 n` (STOP against
  `≤ 0.50 n`). For the 16 widest 4-grams, `first_letter(16)` cost `191,734,439` (`1.837 n`,
  `E_sub`) and `tree(16)` `191,078,504` (`1.830 n`); one first-letter elimination costs about
  `0.12 n` and is nearly independent of the target, which is why `first_letter(16)` is dominated
  by its root eliminations.

## Distinct question

The all-`σ` halving shared complement elimination across all 88 letters and lost to the full walk.
Single-target composition lost because each first-letter root re-eliminates almost all of `L`.
Between them: the targets need only the first letters `U` of the 16 widest 4-grams. Eliminating
the complement of `A_U` once and then splitting `A_U` shares the expensive part across `|U|`
roots without paying to separate the 70-odd letters nobody needs. Does that amortise?

## Definitions (frozen)

Per block (`L`, stable `LF`, initial labelled bands = the `r(L)` runs of `L`):

- **Targets** `t_1..t_16`: the 16 widest distinct length-4 contexts (ties by smallest `lo`),
  exactly as in `derived-acquisition-by-composition`. `c_j` = the first-letter interval containing
  `I(t_j)`. `U` = the distinct `c_j`, sorted by row; `A_U` = their union (a sorted interval list).
- `E(S → T)`: engine steps on the current labelled band partition of `S`, target the sorted
  interval list `T ⊆ S`, result compacted to local coordinates. Labelled bands only.
- **Arms for the root columns `{I(c)}_{c∈U}`:**
  - `S_U` (baseline): `Σ_{c∈U} E(L → I(c))`.
  - `F_U` (union, flat split): `E(L → A_U) + Σ_{c∈U} E(A_U → I(c))`.
  - `H_U` (union, row-balanced halving; **primary**): `E(L → A_U)`, then recursively split a node's
    letter list (row order) into a left and right contiguous part at the cut minimising
    `|rows(left) − rows(right)|` (ties: earliest cut), each child eliminated from its parent
    node's column, until single letters. Halving is the better of the two earlier all-`σ` splits
    (row-balanced, labelled); a single-letter `U` makes `H_U = F_U = E(L → A_U)`.
- **Full 16-target totals** for arm `X`: `X + Σ_j E(I(c_j) → I(t_j))`, the second stage taken
  from that arm's own `I(c_j)` column (band partitions may differ by route).
- Reported: `|U|`, `|A_U|/n`, band count of the `A_U` column, per-level halving step mass.
- Uncharged and stated as such, as in the premises: discovering the intervals and spelling `η`.

## Exactness (gates E0, E1, E2)

- **E0:** 116 held-out blocks, `Σn = 104,398,845`, `Σr(L) = 7,508,693`.
- **E1 (engine consistency):** `S_U + Σ_j E(I(c_j) → I(t_j))` (via `S_U` roots) reproduces the
  earlier `first_letter(16)` exactly: `191,734,439` (`E_sub`) and `386,575,556` (`E_hop`).
- **E2:** every product partition (`A_U`, every halving node, every `I(c)` in every arm, every
  target) is checked row for row against a brute-force first return of `LF` to that interval set,
  in both metrics. Any mismatch halts metrics.

## Decision rules (frozen; primary metric `E_sub`, `E_hop` reported alongside)

- **U1 (amortisation of the roots):** `Σ H_U ≤ 0.50 × Σ S_U` is **PASS**;
  `0.50 < ratio ≤ 0.90` is **IMPROVE** (a real but sub-threshold amortisation, scoped);
  `> 0.90` is **FAIL**. `F_U` and the better of `F_U`/`H_U` are secondary (selected after data,
  so not a verdict).
- **U2 (sub-walk):** with the primary arm, the 16 widest 4-gram derived columns cost fewer steps
  than one full cycle walk iff `Σ total_16(H_U) ≤ 1.00 n` (`n = 104,398,845`). Also reported against
  `tree(16)` (`1.830 n`) and `first_letter(16)` (`1.837 n`).
- **Context (no verdict):** a step count below `n` is not a time below decode; the campaign's
  binding gap is measured time, which this take does not measure.

If U1 fails, the conclusion is scoped: sharing the complement elimination over the needed letters
does not amortise root acquisition in the band-elimination model. If U1 passes and U2 fails, the
roots amortise but the targets' own work keeps multi-target acquisition above a full walk.

## Budget and deliverables

3 active hours in this container; held-out corpus `wikidata.bz2` rebuilt from `origin/bench-data`
`a0692452` (SHA-256 `82f65ace…9915`); last 116 of 233 Open-admitted blocks. Deliverables: a
`#![forbid(unsafe_code)]` probe crate here (public `mibz2` API only), append-only
`INVESTIGATION.md`, raw per-block TSV with `data/SHA256SUMS`, an Atlas product receipt in
`frontier/atlas/products/`, a delta and a `dead-ends.tsv` row if the verdict is a scoped stop.
