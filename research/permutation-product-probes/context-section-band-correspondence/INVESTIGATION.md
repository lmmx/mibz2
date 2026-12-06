# Last-column induction onto first-column context sections

Investigation `permutation-product-discovery--context-section-band-correspondence`,
6 December 2026. Diagnostics and mathematics only: no timing, no Wikidata
decoding, no per-block band check. Frozen protocol: [`protocol.md`](protocol.md)
(SHA-256 `a079307b250e99415ad3152313190c58f3911e599d72d492a4b6ec22872f0f19`,
commit `9720d2f8`), frozen before any check ran.

**Answers.**

1. `v4d` and `derived-column-routing` count the same objects. Endpoint
   induction starts from the last-column runs and is restricted to a
   first-column context interval `I(w)`. Its surviving bands are then exactly
   the runs of the derived column `L_D`, band for band (Theorems 1 and 2).
   The primary row adds `1 + ν − μ` bands in each block where it lies
   outside `I(w)` (Theorem 3). On the held-out blocks this makes the
   difference of 113 = 110·1 + 1·3 + 5·0 the largest the theorem allows,
   so the per-block values are fixed: they are predictions for the
   constructor claim's block-by-block check, not something checked here.
   The frozen prediction P2 had one wrong corner, which is recorded below as
   a counterexample.
2. Upstream structure can supply the *input* of the induction, not its
   *output*. The RUNA/RUNB and MTF symbols give the `L`-runs (the interval
   exchange) directly. No symbol prefix fixes `L_D` (witness below). Open's
   bands can be induced further only onto subsets of Open's own section,
   and `I(top_3gram)` is not one. Within the induction family, elimination
   needs at least `r(L) − r(L_D)` steps (Theorem 4). Priced against a walk
   from the recorded cells, that floor alone leaves essentially no headroom.
   This holds even if all run discovery and table set-up is free. Fewer
   operations will not cross Open; only a lower cost per operation or a
   smaller dictionary step could.

## Setting

`L` is the bzip2 last column of `n` rows, `FL` the forward map (row `x` goes to
the row of its rotation shifted by one, emitting `F[x]`), `p` the primary row.
As a labelled interval exchange, `FL` has one piece per maximal `L`-run: the
`c`-bucket rows that map onto a maximal run of `c` in `L` move by one
translation. `v4d` conjugates `A` to the prefix `[0, m)` and splits pieces at
the anchor boundaries in domain and image. It then eliminates the suffix from
the tail (`endpoint_first_return` in the frozen Stage 1 reference
[`endpoint_ref.py`](../../permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py)),
and its surviving nodes are the reported "surviving bands". `I(w)` is the
first-column context interval (rows whose rotation begins with `w`). `L_D`
gives, at each row of `I(w)` in order, the return word that arrives there.
The **coarsest band partition** of an induced map is its partition into maximal
intervals (in anchor order) of constant label and unit-slope image.

## Theorems and proofs

**Lemma 0 (elimination never splits).** Each elimination step either relinks
one node and shrinks another, or removes one node (equal widths or a self
cycle). Spiral steps shrink one node. Hence nodes are never split, every node
is at all times a set of points sharing one itinerary, and the node count is
non-increasing, falling by at most one per step. *Read directly from
`endpoint_first_return` (lines 82–255): no branch creates a node.*

**Lemma 1 (adjacent rows stay adjacent).** Let `x < x'` be rows whose
rotations share a prefix `u`, so `x = uY` and `x' = uY'` with `Y < Y'`. If the rows
of `Y` and `Y'` are adjacent, then for every `0 ≤ i ≤ |u|` the rows of `u[i:]Y` and
`u[i:]Y'` are adjacent. *Proof.* Any row strictly between them begins with
`u[i:]` (the rotations with a fixed prefix form an interval of rows). Applying
`FL` `|u| − i` times drops that common prefix and keeps the order, so it lands
strictly between `Y` and `Y'`. ∎

**Theorem 1 (intervals: itinerary = coarsest).** For any row interval `J`, the
surviving bands of endpoint induction onto `J` are exactly the coarsest band
partition of the induced map. *Proof.* Surviving nodes are bands (constant
translation and word), so there are at least as many as coarsest bands.
Conversely, let `x, x+1 ∈ J` lie in one coarsest band. They have the same
word `u`, and their images are adjacent in `J` and therefore adjacent rows.
By Lemma 1 their first-step images are adjacent rows with the same letter,
so they lie in one maximal `L`-run. The only cuts are at `J`'s two ends, and
neither can fall between two adjacent rows that both lie in `J`, or between
their images, which leave `J` together or return together. So `x` and `x+1`
start in one node, and by Lemma 0 they finish in one node. ∎

**Theorem 2 (context sections: bands = runs of `L_D`).** For `J = I(w)`, the
coarsest bands of the induced map are in bijection with the maximal runs of
`L_D`: each band's image is a whole run, so `#bands = r(L_D)`. *Proof.* Every
row of a band's image receives the band's word, so the image lies inside
one run. Conversely, let `y, y+1 ∈ I(w)` receive the same word `u`, and let
their preimages be `x = uY` and `x' = uY'`. Suppose a `w`-row `z` lay between
them. Then `z = uZ` with `Y < Z < Y'`, and `Z` begins with `w`, because the
rows beginning with `w` form an interval. Before `|u|` steps the rotations
`u[i:]Z` and `u[i:]Y` agree on their first `|w|` letters, so `z` cannot
return early. Its return word is therefore `u`, and its image `Z` lies
strictly between `y` and `y+1`, which is impossible. So `x` and `x'` are
consecutive anchors with the same word and adjacent images, and they lie in
one band. ∎ No primitivity is used. Theorems 1 and 2 also held on every
non-primitive and multi-cycle column checked.

Theorems 1 and 2 together give the correspondence the question asks for:
**last-column induction restricted to a first-column context interval
produces, as its exact output partition, the run structure of the derived
column.** The `L`-runs are the input pieces. The `L_D`-runs are what remains
of them after every non-`w` row is eliminated. This is not true of Open's
sections, which are not intervals (counterexample in §1.2 of the
[spec](../../../docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md)).
Nor is it true of two-interval sections in general: there the coarsest
partition can be strictly coarser than the surviving bands (3,320 exhaustive
cases below).

**Theorem 3 (primary-row correction).** Let `A = I(w) ∪ {p}` and let `S` be the
number of surviving bands.
- If `p ∈ I(w)`, then `S = r(L_D)`.
- If `p ∉ I(w)` and `p`'s cycle does not meet `I(w)`, then `S = r(L_D) + 1`.
- Otherwise, let `s` be the unique `w`-row whose excursion passes through `p`,
  and `ν(s) ∈ {0, 1, 2}` the number of row-neighbours of `s` in its coarsest
  `L_D` band. Then `S = r(L_D) + 1 + ν(s) − μ`, where `μ ∈ {0, 1}`, and `μ = 1`
  is possible only when `p` is row-adjacent to `I(w)` (`p = lo − 1` or
  `p = hi`).

*Proof.* **Separated case.** The cuts at `p` and `p + 1` make the piece
entering `p` a singleton, so `s` has a unique itinerary and `{s}` survives
alone, and `{p}` likewise. The other `w`-rows keep their excursions. By
Lemma 1 none of the cuts at `lo`, `hi`, `p` or `p + 1` falls between two
adjacent rows of one excursion. So the coarsest `I(w)` bands survive with
`s` removed: `s`'s band of size `b` leaves `ν(s)` pieces, and every other
band is unchanged. The count is `r(L_D) − 1 + ν + 2`. **Adjacent case.** `A` is
one interval, so Theorem 1 gives `S` = the coarsest count. Merges are limited.
`{p}` cannot merge: its word would have to be the word of some `w`-row, which
forces `p`'s rotation to begin with `w`. The remnants of `s`'s old band carry
the full word `r ≠ r₁`. So at most one merge is possible: `{s}` with the
neighbour on `p`'s side, when that neighbour also carries `r₁` and lands next
to `p`. ∎

**Counterexample to frozen P2.** P2 predicted `S = r(L_D) + 1 + ν` for every
meeting outside case. It fails exactly when `μ = 1`. The smallest instance:
column `baa`, `w = a`, `p = 2 = hi`. Rows 0 and 1 both carry `a` and map to 1
and 2 = `p` with unit slope, and no cut separates `p` from `I(a)`. So
`S = 2 = r(L_D) + 1 − 1`. In the checks this happened in 3,314 exhaustive,
1,592 multi-cycle and 22 random cases, all adjacent, all exactly −1.

**Corollary (dictionary).** The distinct words on `A` number
`σ_D + 1 + [r₁ ∉ V_D] − [freq_{L_D}(r) = 1]` in the meeting case, where
`r = r₁r₂` is the return word that `p` splits. `r₂` never coincides with an
existing word, by the same prefix argument.

**Theorem 4 (induction floor and nesting).** Let `N₀` be the number of initial
nodes, `r(L)` plus at most 4 cuts per anchor interval. For any section, the
elimination steps are at least `N₀ − S`. For nested intervals `J' ⊆ J`,
`coarsest(J') ≤ coarsest(J) + 4`, and `coarsest([0, n)) = r(L)`. So
`r(L_D(w)) ≤ r(L) + 4`, and shrinking a context section (lengthening `w`) can
only lower the derived run count, up to `+4` per level. *Proof.* Lemma 0 for the
first claim. For the second: induce from `J`'s coarsest bands. That gives at
most `coarsest(J) + 4` initial nodes, the survivors number no more, and the
coarsest partition is no finer than the survivors. Induction onto `J'` via `J`
is induction onto `J'` (transitivity of first return). ∎

## Checks ([`check.py`](check.py), raw tally [`data/check.json`](data/check.json))

The oracle is the frozen v4 Stage 1 `endpoint_first_return`, run with spirals
on and off; `L_D` is computed independently by walking each excursion. **0
failures** on the restated predictions.

| class | cases | P1, P3 (Theorem 2) | Theorem 3 (restated) | dictionary | Theorem 1 / 4 intervals |
|---|---:|---|---|---|---:|
| exhaustive primitive (binary n ≤ 12, ternary n ≤ 7; every rotation as `p`, every `w` with `|w|` ≤ 3) | 141,806 | all pass | all pass | all pass | 16,557 pass |
| random primitive (1,500 texts, n ≤ 400, skewed σ ∈ {2,3,4,6}, top trigram and its prefixes) | 4,500 | all pass | all pass | all pass | 1,500 pass |
| non-primitive / multi-cycle binary columns (n ≤ 10) | 76,573 | all pass | all pass (incl. 15,027 disjoint) | all pass | 84,331 pass (Theorem 1, floor, full-column count; nesting not run) |

The case split for Theorem 3 (`pcase|ν|adjacency`) is in `data/check.json`.
Frozen P2 misses (all `adjacent`, all `−1`): 3,314 / 1,592 / 22.

**MTF locality witness** ([`witness_mtf.py`](witness_mtf.py), [`data/witness_mtf.json`](data/witness_mtf.json)).
The single-cycle columns `baaaaaaaabca` and `baaaaaaaacab` have `I(a)` = rows
0–8. They agree on every `L` symbol and every MTF symbol through row 8, yet
`L_D[0]` is `acbb` in one and `abcb` in the other. Rows outside the section
decide the return word.

## Held-out Wikidata reconciliation (from recorded aggregates only)

These are recorded figures, not new measurements. `derived-column-routing`
records `k = 2,831,933`, `σ_D = 422,571` and `r_D = 741,399`. Its primary
cases are 5 `Inside` and 111 `OutsideMeeting` (2 below `lo`, 109 at or above
`hi`). In 110 of the 111, the return word `p` splits has frequency 1 in
`L_D`. `v4d` records 2,832,044 anchors (`= k + 111`), 741,512 bands and
422,682 words.

- **Bands.** Theorem 3 bounds each block's excess. Inside blocks contribute 0.
  A frequency-1 block has `ν = 0`, so it contributes `1 − μ ≤ 1`. The
  remaining block contributes `1 + ν − μ ≤ 3`. The maximum, 110 + 3 = 113,
  equals the observed difference. **The theorem therefore fixes every block:**
  +0 for the 5 inside blocks, exactly +1 for each of the 110 frequency-1
  blocks (no adjacency merge), and +3 for the remaining block, whose `s` lies
  strictly inside its `L_D` band (`ν = 2`, `μ = 0`). If the per-block check by
  `derived-column-rle-constructor` finds any other value, that block is a
  counterexample to Theorems 1–3, and `v4d`'s Rust elimination or the census
  differs from the reference.
- **Words.** By the corollary, 422,682 − 422,571 = 111 = Σ `[r₁ new]` + 1. So
  in exactly one of the 111 meeting blocks, the prefix `r₁` that ends at `p`
  coincides with an existing return word.
- **Floor.** `v4d` has `N₀ = 7,509,132` initial nodes. The floor is
  `N₀ − S = 6,767,620` steps against 11,996,922 measured, 1.773× the floor.
  No elimination order or upstream supply of the same pieces can go below
  56.4% of the current step count.

## Pricing against a walk (estimate from recorded cells; no new timing)

A walk that supplies `L_D` decodes the block as it goes, so it costs at least
what Open already costs. Any supply of `L_D` plus its dictionary must
therefore cost less than Open's total minus the derived consumer to pay for
itself. The table uses the `v4d` Stage 3 cells (contended 2-vCPU VM, same
runs). Phase shares come from the single-pass census (`disc` 82.54, `tbl`
215.73, `elim` 384.70, `mat` 164.49 of 847.45 ms), scaled to each cell's
`C`. That scaling is an approximation.

| quantity | ms (4 cells) |
|---|---|
| bar: `ctrl_open_fwd_4lane` C+E | 515–540 |
| derived consumer E (`v4d` E) | 41.8–53.7 |
| **budget for building `L_D` and the dictionary** (bar − E, per cell) | **462–498** |
| `v4d` C measured | 1,024–1,081 |
| `disc + tbl` (35.2%): what MTF/RUNA-RUNB fusion could remove at best | 360–380 |
| `elim` at the Theorem 4 floor (0.564 × 45.4%) | 262–277 |
| `mat` (19.4%): dictionary spelling, required by the consumer | 199–210 |
| **ideal induction route: free upstream pieces, `elim` at floor, `mat` unchanged** | **461–487 (0.98–1.03× the budget, per cell)** |

Even with every upstream saving granted and elimination at its node floor,
the induction route only matches the budget; it does not beat it. **Upstream
structure cannot carry the endpoint-induction route past Open by reducing
operation counts.** What remains is the cost per operation: `elim` runs at
about 32 ns per step against a working set larger than L2, and `mat` is
dictionary hashing and spelling. That is the lever `derived-column-rle-constructor`
prices, by building the table from `L_D`'s runs. This record does not
duplicate it.

**First-letter sections** (`w = c`) are the same family. Their floor is
`r(L) − r(L_D(c))`. By Theorem 4 this is smallest when the section is large,
which is exactly when the chain it shortens is long (`k_c ≈ n·freq(c)`). That
is a trade-off, not a free supply. Open's bands cannot stand in: first
return through Open's map reaches `I(w)` only if `I(w) ⊆ A_open`, every
`w`-row lying in an `L`-run of length at most 16. `I(top_3gram)` avoids thin
runs (sixty-first synthesis), so the condition fails on these blocks.

## Pins

- Base: `origin/master` `31e68d5c`. The oracle is
  `research/permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py`,
  unchanged.
- `data/MANIFEST.sha256` covers every file here. Run with
  `python3 -I check.py` (about 63 s) and `python3 -I witness_mtf.py`.
