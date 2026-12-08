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
- *Found after the checker's first full run (added to this list then, not part of the frozen material):* spin-arb/word-algebra #151, merged 8 December, `library/derivations/2026-12-08-explore--synthesis-51c970.md`. It answers the journal's naming question and proves the departure side independently: its Theorem 2 is Theorem A below, its Lemma 3 is the non-convexity of future classes, its Theorem 4 says past classes are row intervals, and its Theorem 5 is Proposition E. See "Relation to word-algebra #151" below.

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

---

## Results

Checker: [`checker/composition_law.py`](checker/composition_law.py) (Python 3.13, standard library, 22 s). Output: [`data/k1k2.txt`](data/k1k2.txt). **177,398 cases (K1 175,398 exhaustive, K2 2,000 random), 0 failures on all 24 checks**, including 236,518 nested sub-bases for D. Two amendments. The first to the frozen checks, made before the full run and after the smoke run: the real held-out counts turned out to be in **first-target coordinates** (#2845's bundled floor 0, flagged in [routing-and-spelling](../../../docs/journal/2026-12-08-routing-and-spelling/README.md) at 12:24Z), not base-row coordinates. Seven checks were added: six (`Bb …`) so that claim B is also checked in that form, which is the one the quoted real figures use, and `C |C| - N<- identity` for the dual identity stated in claim C. The second, after the first full run and after reading word-algebra #151, adds one check (`A equal-past classes are intervals`, an independent computational reading of #151's Theorem 4) and one census (arrival classes that are not intervals). No frozen check was removed or weakened.

Throughout, **departure** means the LF direction (the clock-fibre floors, text read backwards), **arrival** the Ψ direction (text read forwards). The words "forward" and "backward" in the journal entry mean departure-floor order and its reverse.

### Two facts used everywhere

- **(F1)** If `x, x+1` lie in one run of `L`, then `LF(x+1) = LF(x) + 1` (stability).
- **(F1′)** If `z, z+1` lie in one interval `LF(R)`, `R` a run of `L`, then `Ψ(z+1) = Ψ(z) + 1` (F1 read backwards).

### Theorem A (the departure law). Proved; checked.

*Statement.* Every node of the departure wavefront is a pair `(t, I)`: a level `t` and an interval `I ⊆ B` of base rows such that, for every `s ≤ t`, `LF^s(I)` is an interval inside one run of `L`, and `LF^s(I) ∩ B = ∅` for `0 < s ≤ t`. The rows of `I` therefore have the same departure history `L[LF^t x] ⋯ L[x]`. For any monoid `M` and `h: Σ → M`, the law `P_t = h(L[LF^t x]) · P_{t−1}`, `P_{−1} = 1`, gives `P_t = ĥ(history)` for all of `I` at once, and at a node's exit `P = V(x) = ĥ(w(x))` with return rows `g(x) = LF^{t+1}(x)`. Evaluation costs exactly `N→` compositions, one per node.

*Proof.* Induction on `t`. A floor piece is `LF^t` of an interval of base rows (true at `t = 0`). Splitting at letter changes leaves sub-intervals inside one run each; by F1 their images are intervals; cutting at `lo, hi` keeps intervals. Rows of one sub-interval read one letter at each level by construction, so their histories agree, and the payload is the image of the common history under the homomorphism `ĥ`. ∎

*Fewer payloads (word-algebra #151, Theorem 4; checked here independently).* On each departure floor, the exterior rows with one past form a **single row interval**. Adjacent sub-pieces with equal history can therefore be merged in floor order, and the payload count falls from `N→` to the number of nodes of the trie of return-word suffixes. The check `A equal-past classes are intervals` gives 0 failures over 610,989 exterior past classes in the 177,398 cases. That is a computational second reading of #151's proof, not of its argument. In aggregate, sub-pieces `N→ = 1,160,483` against 984,685 suffix-trie nodes on the small cases; #151 reports a 4.6–8.9% excess on its ranges.

*Remarks.* (i) Nothing but the history is used, so **every** function of the departure history is node-constant, not only homomorphic images. The monoid buys incremental evaluation, one composition per node with bounded payload. (ii) Because the excursion's entry state is unknown when a departure node is formed, a text-forward finite-state quantity (RLE1, CRC) must ride as an element of its transition monoid (a summary), not as a state. That is why #2774's two-counter normal form is the right payload. (iii) The fibre-order lemma of #2845 is the access-order half: the next floor is row-ordered after a stable distribution by letter, because LF is increasing on the `c`-rows onto bucket `c` and buckets are ordered by `c`.

### Lemma B (the asymmetry is shared past against shared future). Proved; checked.

Let the **columns** be the maximal intervals `J ⊆ B` with constant return word, and the **cells** the pairs `(J, t)`, `0 ≤ t < |w_J|`.

*Statement.* (1) Every column lies inside one node at every level of its excursion; each cell lies in exactly one node. (2) On a node `(t, I)` the remaining word (the letters after level `t`) is constant iff `I` lies inside one column. (3) `I` splits into exactly `m(I)` maximal sub-intervals of constant remaining word, `m(I)` the number of columns meeting it. Hence any evaluation of suffix values on the departure floors (ChatGPT's backward sweep, however its queues are arranged) carries
`N↔ = Σ_nodes m = |C| = Σ_J |w_J|` payloads, and

    |C| − N→ = Σ_nodes (m(I) − 1).

*Proof.* (1) Rows of a column share the whole return word, so they never meet a letter change and return together; the wavefront splits only at letter changes and at `lo, hi`. (2) The return word is (remaining) · (history), and the history is constant on `I`, so the remaining word is constant iff `w` is, iff the interval `I` lies in one maximal interval of constant `w`. (3) Adjacent columns in `I` have different `w`, so different remaining words. Summing (3) over nodes counts each cell once by (1). ∎

The excess is exactly the **prefix sharing between adjacent columns**: a node shared by `m` columns is one composition for the departure law and `m` for any suffix evaluation organised by departure floors. For the free monoid, the nodes form an interval-labelled **suffix trie of the return words** (leaves are the columns, in base order), and the cells are the same words written out one per column. The trie of distinct return words is a quotient of it (checked: suffix-trie nodes ≤ `N→` in every case).

**Held-out Wikidata, `fixed:GF:1:4` (quoted, not re-run).** #2845's counts are in first-target coordinates: floor 0 bundles each letter's targets `J_c`. The `Bb` checks prove nothing new mathematically. They confirm, on every small case, that A and B hold in those coordinates, that the census groups are that form's columns, that `S + groups` is its `|C_b|`, and that its nodes are #2845's exterior sub-pieces plus `σ_B` (one level-0 node per letter of `B`). So, from [clock-fibre-wavefront/data/summary.txt](../clock-fibre-wavefront/data/summary.txt):

| held-out, 116 blocks | B1 `fixed:GF:1:4` | B2 `"` bucket |
|---|---|---|
| departure law `N→_b` = sub-pieces + `Σσ_B` | 8,244,961 + `Σσ_B` | 15,008,612 + `Σσ_B` |
| suffix evaluation on departure floors `|C_b|` = `S + groups` | 10,417,084 | 17,196,367 |
| excess `Σ (m − 1)` | 2,172,123 − `Σσ_B` | 2,187,755 − `Σσ_B` |
| ratio `|C_b| / N→_b` | 1.259–1.263 | 1.144–1.146 |

`Σσ_B ≤ 116 · 256 = 29,696`; its exact value is not in the record (`unknown`). So on the real cut, organising a suffix evaluation by departure floors costs about 26% more compositions than the departure law, and that excess is the whole of the fragmentation. It does not compound beyond `|C|`, and `|C|` is the floor for that organisation.

### Theorem C (duality, and where the real asymmetry lies). Proved; checked.

*Statement.* The arrival wavefront has the mirror properties. Its nodes are pairs `(t, K)`, `K ⊆ B` an interval of **return rows**, with `Ψ^s(K)` an interval inside one `LF(R)` for each `s ≤ t`. Their rows share the text-forward prefix of their excursions. The law `Q_t = Q_{t−1} · h(L[Ψ^{t+1} y])` gives `Q = V(x)` at each departure row `x` in `N←` compositions, and `N← ≤ |C|` with `|C| − N← = Σ (m′ − 1)` over arrival nodes, `m′` counting the images `g(J)` of columns met (checked), by the proof of B with F1′ for F1.

So **at the level of nodes the algebra is symmetric between the two filtrations**. A payload is node-constant when it is a prefix in the filtration's own direction: text-suffixes (prepend) on departure floors, text-prefixes (append) on arrival floors. Each direction has its own tree; the cells are their common refinement. The journal's "shared past, unshared future" is the departure half of this statement.

**Two things are not symmetric, and both come from the left compatibility of lexicographic order** (`cu < cv` iff `u < v`, #151's Lemma 1, the FM-index's backward-search property).

**(i) Class convexity.** On arrival floors, the exterior rows with one text-forward prefix need **not** form an interval: 34,782 such classes in 19,404 of the 177,398 cases. Smallest witness found: `L = babaa`, `B = [3, 5)`. Both arrival rows step by Ψ to letter `b`, at rows 0 and 2. Row 1 lies between them and carries the prefix `ba`. So the dual of #151's Theorem 4 fails. The departure payloads can be merged down to trie nodes; the arrival payloads cannot, by row intervals. Prefix classes would be intervals in the BWT of the reversed text, which is the bidirectional-BWT situation #151 names.

**(ii) Access order.** Departure floors come out row-ordered from a stable **distribution** by letter (#2845's lemma). Arrival floors do not: Ψ is increasing on each bucket onto the `c`-rows of `L`, and those interleave across letters, so the next arrival floor is a σ-way **merge** of increasing lists. Smallest witness found: `L = baba`, `B = [1, 3)`. The images `{3}` (letter `a`) and `{0}` (letter `b`) concatenate out of order. A merge was needed in 26,103 of the 177,398 cases.

Neither tree is smaller in general (`N→ < N←` in 29,553 cases, `N→ > N←` in 29,822; totals 1,160,483 and 1,158,483), and both are bounded by `|C|`.

*Proof of the merge claim.* F1′ and stability give monotonicity per bucket only; the witness shows the union need not be sorted. ∎

**Consequence: two-sided quantities cost cells (a bimachine on the tower).** Per row quantities in an excursion, such as the RLE1 state at that byte given the excursion's entry state, or the byte's offset inside its excursion, are functions of the row's **prefix**. A per row quantity is constant on arrival nodes and, by Lemma B, on departure nodes only where those are single columns. A quantity that depends on both sides, prefix and suffix, is constant exactly on the cells. The cheapest exact schedule is therefore the one the journal's step 3 sketches, with the directions assigned:

- whole-excursion summaries on **departure** floors (`N→`, distribution, transition-monoid payload);
- the `|B|`-step walk for offsets and entry states;
- any per-row state on **arrival** floors (`N←`, merge), carrying prefix transformations to apply to each row's entry state.

Doing the second pass on departure floors instead costs `|C|`. Placement of the bytes is still per row, as [the disorder is paid somewhere](../../../docs/journal/2026-12-08-the-disorder-is-paid-somewhere.md) requires. This is an exact cost accounting, not a speed claim. `N←` has not been measured on real blocks.

### Theorem D (composition in stages). Proved; checked.

*Statement.* Let `B′ ⊆ B` be intervals, `g` the first return to `B`, and `D[x] = w_B(x)` the derived column on `B`, whose stable LF under `uv < vu` is `g` (the interval theorem). Then for `x ∈ B′`, `w_{B′}(x) = w_B(g^{k−1}x) ⋯ w_B(g x) w_B(x)`, `k` the first return of `g` to `B′`. The departure wavefront of `(D, g)` over `B′`, with law `P ← w_B(·) · P` (more generally `P ← V_B(·) · P`), returns exactly the excursion values and return rows of `B′` in `L`, and its floors are row-ordered (the fibre-order lemma holds in the derived system).

*Proof.* A `B′`-excursion leaves `B′` and passes through `B` at `g(x), …, g^{k−1}(x) ∈ B ∖ B′` before `g^k(x) ∈ B′`, and between consecutive visits it spells `w_B`. Hence `V_{B′}` is the cocycle `V_B` induced over `g` on `B′` (transitivity of inducing). The rest is Theorem A applied to `(D, g)`, whose stability (with letters ordered by `uv < vu`) is the interval theorem. ∎

This is the cocycle form of the derived-BWT composition law `D_v ∘ D_w ≅ D_{η_w(v) w}` ([derivation-composition-and-branching](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md) §2), for any nested intervals rather than contexts and for any monoid rather than spelled words. The free monoid with `η` as the homomorphism is the original case. **Staging buys reuse, not fewer compositions.** `N→(L, B) + N→(D, B′) < N→(L, B′)` in 206 sub-bases (witness `L = bbaaaaa`, `B = [0,2)`, `B′ = [0,1)`), and `N→(D, B′) > N→(L, B′)` in 2,338. Neither inequality is a law. The first stage's summaries serve every sub-base of `B`.

### Proposition E (columns). Proved; checked, tight.

*Statement.* The number of columns is at most `(r − 1) + [lo > 0] + [hi < n] + 1 ≤ r + 2`, with `r` the number of runs of `L`. The bound is attained (6,893 cases). On every column `g` is a translation.

*Proof.* A column boundary is an adjacent base pair `(x−1, x)` with `w(x−1) ≠ w(x)`. By F1 the pair stays adjacent until the first level `t` at which it separates. There, `(LF^t(x−1), LF^t(x))` is either a letter change of `L` (`r − 1` pairs) or, for `t ≥ 1`, a pair straddling `lo` or `hi` with exactly one row returning (`[lo > 0] + [hi < n]` pairs). Two base pairs cannot first separate at the same boundary pair. If `LF^t(x) = LF^{t′}(x′)` with `t < t′`, then `x` lies at level `t′ − t ≥ 1` on the excursion of `x′`. That is impossible before the return, and at the return the pair `(x′−1, x′)` returned together, so it had one word. Translation: rows of a column share their whole path through runs, so F1 applies at every step. ∎

This is the finite form of the cylinder statement in [deep-research-common-structure](../../../docs/journal/2026-11-18-deep-research-common-structure.md): itineraries are constant on intervals cut by boundary orbits, with no Keane hypothesis. It is the analogue of the classical count for an exchange of `d` intervals induced on a subinterval. That count is cited from the literature, not re-checked here. Its exact discrete form is this proposition, which is also word-algebra #151's Theorem 5, proved there independently. With `r` runs, the departure tree has at most `r + 2` leaves and at most `r + 1` branchings. `N→` is otherwise height: unary chains.

### The framework, in one statement

Over a base interval `B`, LF is the Kakutani–Rokhlin tower of its first-return map `g`. Its columns are at most `r + 2` intervals (E), each with a return word, and its cells are `|C| = Σ_J |w_J|`. The tower carries two filtrations, by departure index and by arrival index. A monoid cocycle `h` induces `V = ĥ ∘ w` on `B`, and inducing composes over nested bases (D). Each filtration evaluates exactly the prefixes in its own direction, one composition per node of its tree (A, C). Anything that needs the other side is constant only on cells, and the excess over the tree is the adjacent-column sharing `Σ (m − 1)` (B). The access orders differ: departure floors distribute, arrival floors merge (C). The forward-fibre law, #2845's fibre-order lemma, the interval theorem's stability and the derived-BWT composition theorem are instances. #2858's Theorem A is the column statement in exit coordinates (that PR is unmerged and blocked, so this cites it as the nearest prior attempt).

**Standing of the names.**

- word-algebra #151 locates, bibliographically:
  - the Kakutani–Rokhlin towers of a discrete interval exchange's first return (Ferenczi–Zamboni);
  - the induced cocycle;
  - backward search and the bidirectional BWT (Ferragina–Manzini; Lam et al.);
  - Durand's derived sequences.
- Two correspondences remain proposals of this record, unchecked against sources:
  - the two-sided cost as the shape of a bimachine (a left and a right sequential function combined);
  - D as transitivity of inducing.

### Relation to word-algebra #151

#151 and this record were written in parallel from the same journal entry; this record's protocol (707d5c112b) predates reading #151. #151 holds the departure side in full: exactness (its Theorem 2 = A), non-convex future classes (Lemma 3), convex past classes and the trie count (Theorem 4), and the bound (Theorem 5 = E, the same expression). This record adds:

- the exact cost of the opposite-side evaluation, `|C|`, with the identity `|C| − N→ = Σ (m − 1)` and the held-out ratio (B);
- the arrival filtration as a dual, exact at node level, with the two failures of symmetry: non-convex arrival classes (dual of Theorem 4 false) and merge against distribution (C);
- the two-pass schedule this implies;
- composition over nested bases, with no count law either way (D);
- an independent computational reading of #151's Theorems 4 and 5.

### What changed in the programme's picture

- ChatGPT's open problem (lifting the backward sweep from rows to intervals) is answered exactly. Organised by departure floors, a suffix evaluation needs `|C|` payloads, about 1.26 `N→` held-out on B1. Organised by arrival floors, it needs `N←`, at the price of a merge per floor.
- The "forward/backward asymmetry" is reformulated. At node level it is not an asymmetry of algebra: payloads ride in the direction of their filtration. It shows in two places. One is class convexity: departure classes are intervals and arrival classes are not. The other is access order: departure floors distribute and arrival floors merge. Both come from the left compatibility of lexicographic order.
- For the journal's step 3 (summaries-first emission), the second pass belongs on arrival floors.

### Next steps (exact handoff; nothing opened in mibz2)

1. **`N←` and the merge cost on real blocks.** Run the arrival wavefront for B1 in #2845's harness: count nodes, merge fan-in and merge inversions per floor, against `N→_b` and `|C_b|`. This is a natural extension of `forward-fibre-summaries` (held by a peer), or a separate take after it integrates.
2. **Library questions,** opened as idea claims in word-algebra and species-calculus (see the delta for the claim ids).
   - word-algebra, after #151: can the arrival filtration be made convex in the reversed text's BWT, synchronised as in a bidirectional index? Do the trilogy's sequential transducers and bimachines state the two-sided cost?
   - species-calculus: is `V` an instance of its noncommutative evaluation along linear orders, and is nested-base composition a substitution?
