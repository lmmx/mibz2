# Registration: slice-projection supply of the derived column

Frozen before any code or data. Investigation
`permutation-product-discovery--section-slice-projection`, mechanism
`context-slice-projection-supply`. Counts and exact identity checks only: no timing, no
decoder change, no production claim.

## Relation to running work

- `derived-column-rle-constructor` (STOP) showed `v4d`'s surviving bands are `L_D`'s runs plus
  the primary-row anchor and split (`741,512 = 741,399 + 111 + 2`) and concluded that a cheaper
  constructor must obtain `L_D`'s runs *without eliminating the non-anchor rows*. This
  investigation prices one such mechanism by exact operation counts.
- `context-section-band-correspondence` and `induction-band-correspondence` hold the band/run
  theorem, the primary-row correction and the information-theoretic upstream question on small
  exhaustive texts. Nothing here re-proves those; this record contributes held-out real-block
  counts for one concrete construction and the depth profile of `L_D`'s run boundaries.

## Definitions

Block: bzip2 last column `L` of length `n`, cyclic `LF`. `w` the most frequent first-column
trigram (as in `derived-column-routing`), `A = I(w)` the first-column row interval of rotations
starting with `w`, `k = |A|`. The primary-row anchor is **not** added; `L_D` here is the cyclic
derived column on `I(w)`.

For `j ∈ A`: `t_j = min{t ≥ 1 : LF^t(j) ∈ A}` and the label
`λ_j = (L[j], L[LF j], …, L[LF^{t_j−1} j])` (preceding return word, read backwards).
`L_D = (λ_j)_{j ∈ A}` in row order; `r_D` its number of maximal runs.

Trie node for a byte string `s` of length `d ≥ 0`:
`N(s) = { LF^d(j) : j ∈ A, t_j > d, λ_j[0..d) = s }` (`N(ε) = A`).

**Lemma (slice projection), to be checked, not assumed:** every non-empty `N(s)` is one
contiguous row interval, `LF^d` is order-preserving from its anchors onto it, and the slice
`L[N(s)]` read in row order equals the projection of `L_D` onto anchors whose label has prefix
`s` (and length `> d`), each mapped to its byte `λ_j[d]`. For a byte `c`, the rows of `N(s)` with
`L = c` either all leave `A` under one more `LF` (child `N(sc)`, contiguous) or all enter `A`
(those labels end at `sc`).

**Slice-projection construction.** Refine `A` top-down over the trie: at node `N(s)` read the
maximal `L`-run pieces of the contiguous slice `L[N(s)]`; each piece either terminates labels or
maps by one `LF` of its start (move-structure arithmetic) into its child. The label partition
of `A`, hence `L_D`'s runs (and with spelled labels, `L_D`), follows without a per-row `LF`
walk. Its operation count is `Q = Σ_s pieces(N(s))`. Also counted: `T` = number of trie nodes,
`B` = branching nodes (slice has ≥ 2 pieces), `Q_B = Σ_{branching} pieces`, `U = T − B` unary
nodes (one piece, which a chain-jump would have to skip).

## Checks before any metric

- **E0 (consistency with prior receipts):** over the 116 held-out blocks `Σ k = 2,831,933` and
  `Σ r_D = 741,399` (`derived-column-routing` census). A mismatch is reconciled before any
  metric is reported.
- **E1 (exactness):** the construction's label partition equals the one from a direct
  per-anchor backward walk on every block (same equivalence classes, same run boundaries); the
  lemma's contiguity, order and projection hold at every node. Also on synthetic texts
  (random, periodic-like, run-heavy) with exhaustive comparison. Any failure is a
  counterexample kept verbatim; no metric is reported for a failing block.

## Comparison and decision rule (frozen)

Reference: `v4d` census on the same 116 blocks, `steps = 11,996,922`,
`initial_nodes = 7,509,132` (constructor receipt
`frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md`).

- **D1 (construction):** admit the slice-projection construction to a priced constructor
  investigation iff `Σ Q ≤ 0.8 × 11,996,922 = 9,597,537`. Otherwise it is a scoped negative.
- **D2 (where the cost sits), reported in either case:** if D1 fails but
  `Σ Q_B ≤ 9,597,537`, the excess is unary chains, i.e. skipping them is the band-composition
  problem that induction already solves; the construction then reduces to induction rather
  than replacing it. If `Σ Q_B > 9,597,537`, even a free chain-jump would not suffice.
- Units are interval-piece operations, comparable to elimination steps only as counts; a pass
  would not by itself predict wall time.

## Descriptive measures (no decision attached)

- **Depth profile of run boundaries:** for each boundary of `L_D` (adjacent anchors with
  different labels) the first index where the labels differ (or the shorter label ends);
  cumulative share at depth `1, 2, 3, 4, 8, 16, ∞`. Depth 1 is visible in the contiguous slice
  `L[I(w)]`, which the MTF stream yields directly (zero `LF`).
- `r(L[I(w)])` against `r_D`, and `T`, `B`, `U` per block (totals, median, max).

Prediction (untested expectation, not a rule): `Σ Q > 9,597,537` because unary chains dominate
(`U ≫ B`), and the depth-1 share is between 40% and 80%.

## Budget

One session, one standalone `#![forbid(unsafe_code)]` crate reusing `derived-column-routing`'s
corpus loader, single-threaded, a few CPU-minutes per pass. No reruns to change a verdict.
