# Exceptional windows of neutral recompression on Wikidata (journal T20)

Investigation `grothendieckian-synthesis--exceptional-windows-wikidata`, base `04e37daf33`.
Source of the question: [journal 2026-12-08, 18:01Z §3 and task T20](../../../docs/journal/2026-12-08-routing-and-spelling/README.md),
with the 18:12Z correction (run T14–T21 on observable-attached bands, not translation bands).

## 1. Question (frozen before any checker code)

Along band-neutral recompression of each real Wikidata BWT exchange, how many pair rounds have a small
corner-adjacent mass fraction μ_t? Condition D(μ\*, C) holds for a block when at most C of its neutral pair
rounds have μ_t < μ\*. Report the smallest such C for μ\* ∈ {0.05, 0.1, 0.25}, and run the switching rule
(admit δ = +1 atoms in a round with μ_t < μ\*). **Is C bounded by a small constant across blocks?**

## 2. Inputs

- The 12 windows of `bench-data:windows/wikidata-20261019` (manifest `bench/wikidata.json`), parsed to the
  BWT column L of every whole bzip2 block, keeping the blocks with n ≥ 65,536 (the 233 blocks of
  `docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/strata/`). The block count and the
  (n, r) of each block must match `wikidata_strata.csv` exactly, or the run is void.
- LF is the stable LF of L. Original labels are the runs of L, so d₀ = r.

## 3. Recompression (the definitions of `observable_recompression_check.py` at 04e37daf33)

- Live rows with first return f and observable o = the itinerary (word of original run labels read along the
  return). A band is a maximal interval of live rows with consecutive images and equal itinerary.
- **Block round** whenever some row's preimage lies in its own band: remove all such self-atom rows; productions
  += number of distinct (band, itinerary length) among survivors whose image was removed.
- Otherwise a **pair round**: atoms are the (source band, target band) classes; c ∈ {0, 1, 2} counts corner
  endpoints (corners are common top/bottom cuts plus 0 and m). μ_t = mass of atoms with c ≥ 1 divided by m.
  Candidates are atoms from P to Q for a bipartition P of the bands; best of 16 bipartitions by removed mass.
  - neutral policy: candidates with c ≥ 1; if the best removes nothing, fall back to all candidates (counted).
  - switched policy at μ\*: as neutral, but a round with μ_t < μ\* takes all candidates (δ = +1 admitted).
  - productions += number of selected atoms.
- Itineraries are carried as (length, polynomial hash mod 2⁶¹ − 1); equality is (length, hash) equality.
- Bipartitions are a deterministic hash of (seed, block, round, try, band), not a library RNG, so that a Python
  reference built from `observable_recompression_check.py`'s own `bands`, `structure`, `choose` and `induce`
  reproduces the C++ run exactly. Seeds {1, 2, 3}; seed 1 is primary.

## 4. Validation (before any Wikidata figure is read)

The C++ run must equal the Python reference (R, every d_t, every μ_t to 1e-12, productions, fallbacks,
switched rounds) on the 9 corpus columns of `recompression_check.corpus()` plus the rotation k = 21 and
L₂₅, for all four policies and seeds 1–3. Any mismatch voids the Wikidata figures until fixed.

## 5. Reported quantities (per block, per seed)

- The μ_t trace of the neutral run (with round type, m_t, d_t) in `data/`.
- C(μ\*) = #neutral pair rounds with μ_t < μ\*, for μ\* ∈ {0.05, 0.1, 0.25}; also min and median μ_t.
- For μ\* ∈ {0 (= neutral), 0.05, 0.1, 0.25}: rounds R, max_t d_t/d₀, Σ_t d_t/d₀, productions (against the
  floor r₂ − 1 and against 1.279 r), switched rounds, fallbacks.

## 6. Decision rules (frozen; applied once, on seed 1 over all 233 blocks)

- **C BOUNDED** if max over blocks of C(0.1) ≤ 4 (the 18:01Z synthetic window had 3 rounds below 0.1).
  **C SPREAD** otherwise; then report its distribution and its Spearman correlation with r and with R.
  The same rule is reported, unverdicted, for μ\* = 0.05 and 0.25.
- **SWITCHING PAYS** at μ\* if total rounds over the blocks fall by at least 10% against neutral, every block
  keeps max_t d_t/d₀ ≤ 2, and total productions rise by at most 5%. **SWITCHING NEUTRAL** if rounds change by
  less than 10%. **SWITCHING COSTS** otherwise.
- Seeds 2–3 are a sensitivity check; they do not change the verdict but are reported if they would.

## 7. Budget

At most 4 hours wall and 2 CPU-hours on the development host; one checker, no queue or workstation use.
The n of these blocks is nearly constant (≈ 0.9 M), so this record cannot test growth of C with n; it tests
the spread of C at production scale.
