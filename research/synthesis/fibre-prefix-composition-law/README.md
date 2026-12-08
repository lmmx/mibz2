# The composition law of monoid-valued excursion values over the fibre filtrations

- **Investigation:** `grothendieckian-synthesis--fibre-prefix-composition-law`
- **Mechanism:** `filtration-direction-payload-law`
- **Run:** `20261208T124741Z-3408f9` (owner preference: the composition law of monoid-valued prefixes over the fibre filtration and its forward/backward asymmetry, step 2 of [the forward-fibre journal entry](../../../docs/journal/2026-12-08-forward-fibre-evaluation/README.md)).
- **Frozen protocol base:** `origin/master` `19d7b0af7b` (8 December 2026). Written before any checker code. Nothing was run beforehand.
- **Draws on (provenance only):** `docs/journal/2026-12-08-forward-fibre-evaluation` (#2854), `research/synthesis/clock-fibre-wavefront` (#2845), the interval theorem (`docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md`) and the derived-BWT composition theorem (`.../derivation-composition-and-branching.md` §2).
- **Not in scope.** The live hold `grothendieckian-synthesis--forward-fibre-summaries` runs the forward wavefront with RLE1/CRC payloads on the real held-out blocks and prices it. This record owns no real-data run, no timing and no decoder change. It is mathematics with exhaustive small-case checks; the only real-data figures it uses are quoted from integrated records, with the identification of definitions checked on small cases.

---

## Frozen pre-data protocol

### 1. Question

The forward-fibre entry proved informally that one monoid value per forward sub-piece carries the exact excursion prefix for all its rows, because the rows of a sub-piece "share their past but not their future", and that ChatGPT's backward sweep fragments for that reason. Its step 2 asks for the composition law written formally, with that asymmetry as the central lemma, and for the names the asymmetry has elsewhere.

> For a stable LF of any column and any base interval `B`, which monoid-valued functions of an excursion are constant on the pieces of the **departure** filtration (the clock-fibre floors, indexed by steps since leaving `B`) and which on the pieces of the dual **arrival** filtration (indexed by steps until returning)? What does each evaluation cost exactly, counted in compositions? Is the asymmetry between "forward" and "backward" or between payload direction and filtration direction? Does the law compose over nested bases, as the derived-BWT composition theorem does for words? What bounds the number of distinct excursion classes?

Form sought: **(a)** a small framework (the Kakutani–Rokhlin tower of LF over `B` with a monoid cocycle) in which the forward-fibre law, the clock-fibre order lemma and the derived composition law are instances, with **(d)** a reformulation of the asymmetry, its first consequences derived and checked.

### 2. Material (at the base above)

- `docs/journal/2026-12-08-forward-fibre-evaluation/README.md` and `fibre_prefix_check.py` (the wavefront and the 59,842-case free-monoid check).
- `research/synthesis/clock-fibre-wavefront/README.md` (fibre-order lemma; Ψ counterexamples; held-out `W`, `S`, groups for `fixed:GF:1:4`).
- `docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md` (the interval theorem: the derived column `D[g(x)] = w_x` has stable LF equal to first return, letters ordered by `uv < vu`).
- `docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md` §2 (`D_v ∘ D_w ≅ D_{η_w(v) w}` for contexts).
- `docs/journal/2026-11-18-deep-research-common-structure.md` (cylinders of LF cut by boundary orbits).
- Unmerged, cited only as nearest prior attempt: PR #2858 (`residual-frontier-evaluation`, Theorem A: first return is increasing on each return-word class).

### 3. Definitions (frozen)

- A **column** `L[0..n)` over an ordered alphabet; `LF` its stable LF; `Ψ = LF^{-1}`. Every column (not only BWT images of primitive texts) is admitted; LF of any column is a permutation.
- **Base** `B = [lo, hi)`. For `x ∈ B`, the excursion `x = x_0, x_1 = LF x_0, …, x_τ = g(x) ∈ B`, with `x_t ∉ B` for `0 < t < τ`. Its **return word** (text-forward) is `w(x) = L[x_{τ-1}] ⋯ L[x_1] L[x_0]`.
- A **monoid cocycle**: a monoid `M` and `h: Σ → M`; `ĥ: Σ* → M` the induced homomorphism; the excursion value `V(x) = ĥ(w(x))`.
- **Tower cell:** row `z = x_t`, `0 ≤ t < τ(x)`, has **departure index** `t` and **arrival index** `τ(x) − t`. Every row of a cycle that meets `B` has exactly one of each.
- **Columns** of the tower: the maximal intervals `J ⊆ B` on which `w` is constant. **Cells:** `C = {(J, t) : 0 ≤ t < |w_J|}`; `|C| = Σ_J |w_J|`.
- **Departure wavefront** (the journal's and #2845's): floor 0 is `B`; each floor piece is split at letter changes of `L` and mapped by `LF`; images are split at `lo, hi`; parts in `B` exit. Its **nodes** are the sub-pieces, `N→` their number. Payload law: `P ← h(c) · P`.
- **Arrival wavefront** (new here): floor 0 is `B` read as arrival rows; each piece is split at the boundaries of the intervals `LF(R)` for `L`-runs `R` and mapped by `Ψ`; images are split at `lo, hi`; parts in `B` are departures and exit. `N←` its nodes. Payload law: `Q ← Q · h(c)` with `c = L[Ψ y]`.
- **Backward over departure:** the suffix values `V(LF^t x)`-remainders evaluated on the departure floors (ChatGPT's sweep). Its payload count `N↔` is the number of maximal sub-intervals of departure nodes on which the remaining word is constant.

### 4. Claims and checks (frozen)

Claims to be proved in the record (statements may be sharpened, not weakened, by the proofs):

- **A (departure law).** Departure history is constant on departure nodes; one composition per node gives `V` exactly; `N→` equals the number of (level, maximal common-past interval) pairs.
- **B (asymmetry).** On a departure node the remaining word is constant iff the node lies in one column; `N↔ = |C|`; `|C| − N→ = Σ_nodes (m − 1)` with `m` the node's columns.
- **C (duality).** The arrival wavefront carries text-forward prefixes piece-constantly with `N←` compositions, `N← ≤ |C|`. Its floors are **not** row-ordered by bucket concatenation (a merge is needed), whereas departure floors are (stable distribution). So the algebra is symmetric between filtrations and the access order is not.
- **D (stages).** For `B' ⊆ B`, the departure wavefront on the derived system `(D, g)` over `B'`, with letters the return words of `B` ordered by `uv < vu` and prepending as the law, gives exactly the excursion values of `B'` in `L`; the derived floors are row-ordered.
- **E (column bound).** The number of columns is at most `(r − 1) + [lo > 0] + [hi < n] + 1 ≤ r + 2`, `r` the runs of `L`.

Checks (`checker/composition_law.py`, Python 3 standard library):

- **K1 exhaustive.** Every column over `{a,b}` with `n ≤ 10` and over `{a,b,c}` with `n ≤ 7` (arbitrary columns, not only BWT images), every base interval: A–E, with payloads in the free monoid and in a non-commutative transformation monoid (maps of `{0,1,2,3}`), compared with direct LF walks. D is checked for every sub-interval `B' ⊆ B` when `n ≤ 8` (binary) and `n ≤ 6` (ternary).
- **K2 random.** 2,000 seeded random columns of length 10 to 300 over an 11-letter JSON-like alphabet, one random base and one random sub-base each.
- Zero mismatches required for A, C (values), D, E and the identities of B. Arrival floors that need a merge are counted, not required to be zero; at least one witness is required for the claim of C.
- **Real data.** No new run. The held-out `fixed:GF:1:4` figures `N→ = 8,244,961` (#2854) and `|C| = S + groups = 10,417,084` (#2845) are quoted, with the identification of `S + groups` with `|C|` checked in K1 against a re-implementation of the census grouping (maximal translation intervals with constant word). `N←` on real data is not measured.

### 5. Budget

One session. Checker under 15 minutes. At most one repair of the checker per claim. A claim that fails its check is reported as refuted with the witness, not re-stated.
