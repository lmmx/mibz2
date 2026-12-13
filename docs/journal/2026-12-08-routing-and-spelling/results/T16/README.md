# T16 atom-type census on the 233 Wikidata blocks: investigation record

Investigation `explore--atom-type-census` (claude-code, session `7f3c4a6a95aa`), mechanism `journal-t16-atom-type-census`. Append-only. Answers swarm task **T16** of [routing and spelling](../../README.md) (17:24Z), with the 18:12Z correction applied: bands carry the itinerary observable, as in `observable_recompression_check.py`, not the translation bands of `recompression_check.py`.

This is exploratory evidence. No decision rule was frozen before the data, and nothing here qualifies a production change.

## Question

For each block and level, count the atoms with c = 0, 1 and 2 corner endpoints and weigh their masses. Check #atoms = 2d − 1 − z and Σδ = 2d − 3 − 3z, where δ = 1 − c. Then ask what the corner-adjacent mass fraction μ = (mass of c ≥ 1 atoms)/m is on real BWT exchanges, and how it evolves under Rauzy and under neutral rounds.

## Method

- **Inputs.** Source `origin/master` `04e37daf33` (computed there; filed under `results/T16/` per the 18:25Z harness notes). `wikidata.bz2` was rebuilt from the windows kept on the `bench-data` branch, because `dumps.wikimedia.org` no longer serves the 20261019 dump. `bench/wikidata.py fetch` kept all 12 windows by SHA-256, and `build` checked the corpus SHA-256 (`82f65ace…`). The blocks with at least 65,536 rows are the journal's 233 blocks, numbered as in `examples/induction_trace.rs`. [`dump_columns.rs`](dump_columns.rs) wrote each block's BWT column, using `mibz2::mtf::mtf` as `induction_trace` does. Its output came to 209,697,662 rows and 15,141,602 runs, the journal's figures exactly. [`results/columns.jsonl`](results/columns.jsonl) records each block's n, primary row and CRC.
- **Census.** [`atom_type_census.py`](atom_type_census.py) defines the terms. Atoms are the intervals of the common refinement of the band cuts and the image cuts. Corners are the cuts that are both, plus the domain ends. Each level's census asserts both identities.
- **Neutral path.** This is the 17:24Z band-neutral recompression, the `c1` policy of `observable_recompression_check.run`. Block rounds come first; then each pair round takes the best of 16 random bipartitions by removed mass, restricted to c ≥ 1 atoms, and falls back to all candidates if nothing is selectable. The bipartition generator is NumPy's `default_rng([9, block])`.
- **Rauzy path.** Right-end Rauzy–Veech removes the atom at the right end of the domain, one step at a time. It runs at band level with linked top and bottom orders, and it keeps bands maximal under itinerary equality. A census is taken when m first falls to n·2^(−k/4) or below.
- **Itinerary equality.** Itineraries are compared by length and a double polynomial hash with moduli 2³¹ − 1 and 2³¹ − 19. This is probabilistic. The validation below compares the hashed runs against exact tuples.
- **Validation (`--validate`).** The test inputs are the journal's eleven small cases: the `recompression_check` corpus, L₂₅, the rotation with k = 21, and the two-storey examples with M = 16 and 32.
  - The neutral path reproduces `observable_recompression_check.run(..., 'itin', 'c1')` exactly under the same Python RNG stream: rounds, the d sequence, productions, fallbacks and μ.
  - The band-level Rauzy census equals a row-level replay on exact tuple itineraries at every step: m, d, z, and the counts and masses by c.
- **Reproduction.** Build `dump_columns.rs` as a binary depending on this crate. Then run `dump_columns wikidata.bz2 COLS > columns.jsonl`, `python3 atom_type_census.py COLS columns.jsonl OUT`, and `python3 aggregate.py OUT`. On the 4-vCPU container all 233 blocks took 1,086 CPU-seconds.
- **Outputs.**
  - [`results/blocks.csv`](results/blocks.csv) has one row per block: the level-0 census and the path summaries.
  - [`results/trajectory.csv.gz`](results/trajectory.csv.gz) has the census for each block and path at the first level with m ≤ n·2^(−k/4).
  - [`results/summary.txt`](results/summary.txt) has the pooled figures.
  - The raw per-level JSONL (116 MB, 682,336 neutral levels and 17,700 Rauzy checkpoints) is not committed; rerunning reproduces it.

## Results

**0. The identities hold everywhere checked.** They held at all 682,336 neutral levels, at the 17,700 Rauzy checkpoints and at every level of the validation inputs. Two independent cross-checks against recorded figures also pass:

- From z₀, Σ(2(r − 1) − z₀)/Σr = **1.2203**, the journal's 1.220r floor (T9).
- Right-end Rauzy with itinerary bands takes **1.8122 r** steps, the journal's 1.812r.

**1. Real BWT exchanges start corner-heavy.** μ₀ runs from 0.541 to 0.683 per block, with a median of 0.625; pooled, it is 0.623. At level 0, z₀/(r − 1) = 0.78.

| level 0, pooled over 233 blocks | c = 0 | c = 1 | c = 2 |
|---|---:|---:|---:|
| atoms | 4,475,306 (24.2%) | 4,393,784 (23.8%) | 9,608,611 (52.0%) |
| mass (rows) | 79,021,706 (37.7%) | 63,778,409 (30.4%) | 66,897,547 (31.9%) |

Most atoms are whole-band exchanges (c = 2, where B vanishes and A becomes AB), but they are short. The c = 0 atoms carry the most mass per atom: 17.7 rows on average, against 7.0 for c = 2.

**2. Under neutral rounds μ collapses, and the corners with it.** The path makes fast progress early. Half the rows go in a median of 5 rounds, with a maximum of 7, and d never rises above d₀ (max d/r = 1.0; 47 block levels in all). Then μ falls:

| m ≈ n·2^(−k/4) | k = 0 | 4 | 8 | 12 | 16 | 24 | 32 | 40 | 48 | 56 |
|---|---|---|---|---|---|---|---|---|---|---|
| neutral, median μ | 0.625 | 0.413 | 0.141 | 0.016 | 0.0068 | 0.0028 | 0.0031 | 0.0091 | 0.032 | 0.137 |
| neutral, median z/(d − 1) | 0.78 | 0.66 | 0.28 | 0.033 | 0.016 | 0.005 | 0.004 | 0.011 | 0.036 | 0.15 |
| neutral, median d/r | 1.0 | 0.41 | 0.19 | 0.13 | 0.10 | 0.057 | 0.025 | 0.008 | 0.002 | 0.001 |
| Rauzy, median μ | 0.625 | 0.525 | 0.541 | 0.445 | 0.393 | 0.419 | 0.799 | 0.910 | 0.973 | 1.0 |
| Rauzy, median z/(d − 1) | 0.78 | 0.78 | 0.61 | 0.22 | 0.35 | 0.53 | 0.78 | 0.89 | 0.96 | 1.0 |

- The fraction of interior corners collapses from 0.78 to below 0.01. Once that happens, almost every surviving atom is c = 0, and the c ≥ 1 mass is essentially the atoms at the two domain ends. In 86.7% of all 682,289 neutral pair rounds μ < 0.01, and in 97.7% μ < 0.05. The per-block minimum μ has a median of 0.00086, against 0.011 in the journal's worst small case (periodic + noise).
- **Rounds are linear in r, not logarithmic.** The neutral round count R runs from 1,160 to 6,799, with a median of 2,837. R/r has a median of 0.047 (0.022–0.079), corr(R, r) = 0.76, and R/log₂ n has a median of 143. Rows fall to 0.1n in a median of 91 rounds, and to 0.001n in 2,592. The median Σd/r is 137, and the path's productions total 1.805r.
- So at production scale the band-neutral (c ≥ 1) restriction meets the obstruction 18:12Z found on the tier families. Without an amortised lower bound on μ, it is not a logarithmic schedule. The collapse goes with the corners: z/(d − 1) falls in step with μ. Why batched c ≥ 1 rounds do not regenerate corners is not established here.

**3. Under Rauzy μ dips, then recovers.** The one-atom-at-a-time right-end induction keeps the median μ between 0.29 (at m ≈ n/2⁵) and 0.63. It then rises to 1 as the exchange shrinks. The per-block minimum at the checkpoints runs from 0.071 to 0.384, with a median of 0.263. Here z/(d − 1) dips to about 0.22 near m ≈ n/8, then returns to 1. Sequential Rauzy regenerates corners; batched c ≥ 1 rounds do not.

**Answer to T16.** The corner-adjacent mass fraction of the real Wikidata exchanges is about 0.62 at the start. Rauzy keeps it of order one, at a median of 0.26 or more. Band-neutral rounds drive it to about 10⁻³ within a few dozen rounds, which makes their round count linear in r (about r/21). The T14 hypothesis, "R logarithmic with d ≤ d₀", holds for d but fails for R at production scale under the c ≥ 1 policy. This fits the 18:25Z bound R = O(μ*⁻¹ log n): the measured R/log₂ n (median 143) sits well inside μ*⁻¹ (median about 1,160), so the bound is not tight here, but μ* is what drives R. The remaining question for the steering exchange is whether the 18:12Z stretch criterion (T22) avoids this corner collapse on the same blocks.

## Attempts

1. 2026-12-08, `04e37daf33`: the census as above, with all 233 blocks and seed 9. No other variants.
