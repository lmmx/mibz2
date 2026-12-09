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

`sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates `data/` byte for byte (`data/SHA256SUMS`; raw per-arm outputs, with full d_t, m_t and μ_t traces, hash to `f28b21a0…` itinerary/c1, `70b79069…` itinerary/full, `d2976350…` height/c1, and only the full-policy traces are committed). Development container, 4 threads: under 3.5 minutes for corpus recovery, preparation, C1 and all three arms.

### C1 and C2

- **C1:** 60 of 60 (observable, policy, case) runs identical to the Python reference (`data/c1.txt`).
- **C2:** 431 CRC-checked blocks, 233 admitted; Σ n = 209,697,662 and Σ r = 15,141,602 as guarded. Σ (r₂ − 1) = 18,477,468 equals the recorded `floor` of `closure_wikidata.jsonl` exactly (1.220r). No block reached the cap; no assertion fired.

### Verdicts (primary arm: itinerary bands, c ≥ 1 atoms, conditional-expectation bipartitions)

- **Q1 NEUTRAL.** max_t d_t = d₀ = r on all 233 blocks: d never rises above d₀. It is almost monotone: 6 increases d_{t+1} > d_t in total, none past d₀.
- **Q2 NOT LOGARITHMIC.** R > 16 log₂ n on every block. R runs from 1,319 to 6,045 (median 2,710), which is 67 to 306 times log₂ n (median 137), and 0.023r to 0.070r (median 0.045r; correlation with r 0.80). Σ_t d_t / r has median 136 (pooled 147).

| arm | R min / median / max | R / log₂ n median | max d / d₀ | Σ d / r pooled | productions | / (r₂ − 1) | / recorded 1.279r | median μ_t (block median) |
|---|---|---|---|---|---|---|---|---|
| itinerary, c ≥ 1 (primary) | 1,319 / 2,710 / 6,045 | 137 | 1.000 | 146.9 | 1.842r | 1.509 | 1.440 | 0.0016 |
| itinerary, all P→Q atoms | 23 / 24 / 27 | 1.2 | 1.000 | 3.4 | 1.735r | 1.422 | 1.356 | 0.969 |
| return time, c ≥ 1 | 1,498 / 2,473 / 5,716 | 125 | 1.000 | 127.4 | 1.799r | 1.474 | 1.407 | 0.0018 |

Productions are power rules plus pair cells: 59 power rules in the primary arm (57 block rounds on 45 blocks), the rest cells; no fallback was ever needed. min μ_t is 0.00018 at worst and 0.00037 at the block median.

### Where the rounds go (descriptive, after the verdicts; `checker/tail.py`)

- **A fast head.** d halves within 2 rounds (at most 4) and the live rows halve within 2 (at most 5): the first rounds see μ_t ≈ 0.65, 0.54, 0.43, … and remove most of the mass.
- **A linear tail.** Reaching d ≤ d₀/10 takes a median 154 rounds, and the remaining rounds are a median **94%** of R. In that tail each round removes a median **2.34 bands** (1.79 to 4.47). Corners are rare once the bulk has gone, so there are only a few c ≥ 1 atoms per round, as in ChatGPT's 18:12Z two-storey family. R is therefore roughly (bands left at the tail) / 2.3, linear in r, and correlates with 1 / median μ_t (0.87; R · median μ_t lies between 2.3 and 6.4).
- **The restriction buys nothing here.** Dropping it (every P→Q atom of the conditional-expectation bipartition) keeps d ≤ d₀ on every block (4 increases in total, none past d₀), finishes in 23 to 27 rounds (1.2 log₂ n), reaches d₀/10 within 8 to 10 rounds, and uses *fewer* productions (1.735r against 1.842r). Band neutrality holds on real blocks without the c ≥ 1 rule; the rule only lengthens the tail.
- **Observable.** Return-time bands behave like itinerary bands (R median 2,473; 2,217 block rounds against 57, because forgetting letters makes more rows share a band with their predecessor).

### What this answers, and what it does not

- T14's question is answered **no** for the c ≥ 1 policy: d never exceeds d₀, but the rounds are not logarithmic. They grow linearly in r through a tail of a few corner-adjacent atoms per round.
- Real data does not need the policy's guarantee. Unrestricted pair rounds by conditional expectation are band-neutral on all 233 blocks *empirically* and logarithmic. This is no theorem: the 18:12Z compounding certificate and the two-storey family show that unrestricted or c ≥ 1 rounds can misbehave on constructed inputs.
- Productions stay at 1.42 to 1.51 times the r₂ − 1 floor and 1.36 to 1.44 times the recorded Rauzy schedule's 1.279r steps. Recompression rounds trade a larger count for depth. T15 prices a round; T22 (the stretch policy) is the natural test of whether a policy with a proven price can keep the full policy's depth.
