# Band-neutral recompression on Wikidata (journal T14)

- **Investigation:** `grothendieckian-synthesis--band-neutral-recompression-wikidata`
- **Mechanism:** `wikidata-neutral-recompression-rounds`
- **Frozen protocol base:** `origin/master` `04e37daf33` (8 December 2026, run 20261208T181813Z-ab99f2). Written before any Wikidata block was run through the checker. Run beforehand: corpus recovery and column preparation (below), and the small-case reference agreement (section 6, C1).
- **Draws on (provenance only):** `docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py` and `recompression_check.py` at `04e37daf33` (the round loop, bands, atoms and policies), `docs/journal/monodromy/2026-11-15-width-orders/closure_wikidata.jsonl` (the recorded largest-cell schedule, 1.279r).

---

## Frozen pre-data protocol

### 1. Question

Swarm task T14 of [routing and spelling](../../../docs/journal/2026-12-08-routing-and-spelling/README.md) (17:24Z), run as the 18:12Z correction requires: with **observable-attached bands** (the itinerary observable of `observable_recompression_check.py`), not the translation bands of `recompression_check.py`.

> On the 233 Wikidata blocks, run block rounds and bipartition pair rounds restricted to c ≥ 1 atoms, with bipartitions chosen by conditional expectation. Report rounds R, max_t d_t / r, Σ_t d_t / r, pair cells plus power rules against r₂ − 1 and the recorded 1.279r, and min and median μ_t. Is R logarithmic, with d never above d₀, at production scale?

Form: **(c) a census** with frozen verdicts. No constructor, no timing claim, no decoder change.

### 2. Material

- Corpus: `bench-data` `a0692452b6`, `windows/wikidata-20261019` (12 windows, corpus SHA-256 `82f65ace…9915`), recovered into 431 CRC-checked blocks by `docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py`.
- Columns: `research/synthesis/interval-cut-position-census/checker/prep.cpp`, unmodified (checks each last column L by inversion, admits 233 blocks: 117 `train/`, 116 `heldout/`). All 233 are used; there is no train/held-out decision here. Guard: Σ n = 209,697,662 rows and Σ r = 15,141,602 runs, as in the journal and `closure_wikidata.jsonl`.

### 3. The round loop (exactly the committed checker's `run`, one documented change)

`checker/neutral.cpp` is a compiled port of `observable_recompression_check.run`:

- **Bands:** maximal intervals of live rows with consecutive images and equal observable. Original labels are the runs of L, so with the itinerary observable d₀ = r.
- **Block round** (when some row's predecessor lies in its own band): remove those rows; one power production per distinct (band, new itinerary length) among the survivors that skipped rows.
- **Pair round:** atoms (A, B) are the rows whose predecessor band is A and own band B (contiguous; asserted). c = number of the atom's two ends that are corners (a top cut that is also a bottom cut, plus 0 and m). μ_t = mass of c ≥ 1 atoms / live rows. Candidates are atoms with A ∈ P, B ∈ Q and c ≥ 1; one production per removed atom. If the c ≥ 1 selection removes nothing, fall back to all P→Q atoms and count the fallback.
- **The change:** the bipartition is chosen by the **method of conditional expectations** (as T14 asks), not the best of 16 random draws: bands are decided in index order, each put on the side with the larger conditional expected removed mass, P on ties. This guarantees at least a quarter of the eligible mass per pair round, and is deterministic.
- Itineraries are carried as two 61-bit polynomial hashes and the length (a collision could only merge two bands wrongly; the reference agreement below would not see one).

### 4. Arms

- **Primary:** itinerary bands, policy c1 (T14).
- **Secondary, descriptive only:** itinerary bands with policy full (every P→Q atom), and return-time ("height") bands with policy c1. These price what the c ≥ 1 restriction and the observable cost; they decide nothing.

### 5. Quantities (per block and arm)

n, r, d₀, r₂ − 1 (distinct pairs (label x, label LF x) minus one), R (block and pair rounds), fallbacks, max_t d_t / d₀ and / r, rounds with d_t > d₀, Σ_t d_t / r, productions (power + cells), min and median μ_t, the smallest removed fraction of any round, and the full d_t, m_t and μ_t traces. The recorded schedule's steps per block are `reducing_then_largest_cell[0]` of `closure_wikidata.jsonl`, matched by (n, runs).

### 6. Exactness checks

- **C1 (small cases, before data):** `checker/reference.py` runs the committed module's own `init`, `bands`, `induce` and `structure` with the same conditional-expectation chooser on 15 cases (two-storey M = 6…32, tiers k = 4, 8, L₁₀, L₂₅, rotation k = 21 and the journal's seven BWT corpus texts) under both observables and both policies. neutral.cpp must agree on R, the whole d_t trace, productions, fallbacks, every μ_t, and r₂ − 1: **60 of 60 identical** at freezing.
- **C2 (Wikidata):** the guards of section 2; every block terminates within the cap; no assertion fires (atom contiguity, pair rounds non-chaining, every round removes a row).

### 7. Decision rules (frozen; primary arm, all 233 blocks)

- **Q1, neutrality.** `NEUTRAL` if max_t d_t ≤ d₀ on every block; otherwise `NOT NEUTRAL`, with the number of blocks and the largest max_t d_t / d₀.
- **Q2, rounds.** With ℓ = log₂ n per block: `LOGARITHMIC` if R ≤ 4ℓ on every block; `NOT LOGARITHMIC` if R > 16ℓ on any block; otherwise `UNDECIDED` (reported with the distribution of R / ℓ).
- **Productions** (Σ prods against Σ (r₂ − 1) and against the recorded 19,363,539 = 1.279r steps) are reported, not decided: they are a different count (one per removed atom or power class) from Rauzy steps.

### 8. Budget

One session. C++17, standard library only, single-threaded per block (blocks in parallel), a cap of 100,000 rounds per block, under one hour of wall time for all arms. At most one repair of the checker for a bug found by C2 before results are read.

---

## Results

*(filled after the run; the protocol above is not changed)*
