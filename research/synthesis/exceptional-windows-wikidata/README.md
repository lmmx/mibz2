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

## 8. Execution notes (after freezing)

- Checker: [`checker/windows.cpp`](checker/windows.cpp); Python reference [`checker/reference.py`](checker/reference.py);
  aggregation [`checker/summarise.py`](checker/summarise.py); exploratory anatomy of switched rounds
  [`checker/switch_anatomy.py`](checker/switch_anatomy.py) (not a frozen rule). `sh checker/run.sh WINDOWS_DIR WORK_DIR`
  regenerates `data/`.
- The `block` key of the bipartition hash is the index of the large block **within its window** (0, 1, …), not a
  global index; the §3 rule is otherwise as frozen.
- The trace is kept for seed 1: switched runs in full (`data/trace-switched-seed1.csv.gz`: round kind, m_t, d_t,
  μ_t, removed rows), and the neutral run as μ_t in parts per million, one line per block
  (`data/neutral-mu-ppm-seed1.tsv.gz`); the full neutral trace (660k rounds) is regenerated by `run.sh`.
- Validation (§4) passed: C++ and Python agree byte for byte on all 120 corpus runs (10 corpus entries × 3 seeds × 4
  thresholds, covering 9 distinct columns: `recompression_check.corpus()` has 8 columns including `L_25`, which equals
  `Lk(25)` and is tested twice under distinct `block` hash keys, plus `rotation k=21`). The block set is the 233 blocks
  of `wikidata_strata.csv`, with equal n and r. Every LF is a single cycle; no run hit the round cap. 4 cores, about
  25 minutes wall.

## 9. Results (seed 1 primary; seeds 2–3 agree in every verdict) — [`data/summary.txt`](data/summary.txt)

**Verdict: C SPREAD.** Neutral (c ≥ 1) recompression on real Wikidata exchanges has no exceptional *windows*:
it enters a permanent low-μ regime.

- μ_t falls below 0.25 by pair round 6–12, below 0.1 by round 11–19 and below 0.05 by round 16–28 in every block;
  at least 98.2% of all neutral pair rounds occur from the first μ_t < 0.1 onward (median 99.5%,
  `data/switch_anatomy.txt`), and directly from `data/neutral-mu-ppm-seed1.tsv.gz` at least 96.8% of those remaining
  pair rounds stay below 0.1 (median 99.2%; all 233 blocks rebound to 1.0 in the small-m tail and 182/233 briefly
  oscillate above 0.1 near entry).
- Smallest C with D(μ\*, C), over the 233 blocks:

  | μ\* | min | median | p90 | max | C / R (median) |
  |---|---|---|---|---|---|
  | 0.05 | 847 | 2,769 | 4,370 | 6,865 | 0.977 |
  | 0.1 | 864 | 2,797 | 4,396 | 6,896 | 0.987 |
  | 0.25 | 879 | 2,816 | 4,417 | 6,912 | 0.993 |

  C is essentially R itself (Spearman(C, R) = +1.000) and grows with the run count (Spearman(C, r) = +0.54).
  The median block-median μ_t is 0.0032 and the smallest μ_t seen is 0.00022. At μ_t ≈ 0.003 even selecting every
  c ≥ 1 atom would remove at most 0.3% of the live rows in a round, so a better bipartition than best-of-16 cannot
  rescue this trajectory by a constant factor (this is a statement about the observed trajectory, not a
  policy-free bound).
- Neutral rounds: median R = 2,835 (904–6,930), about 143 log₂ n; Σ_t d_t/d₀ median 140.6; d never exceeds d₀;
  zero fallbacks. So the linear-round obstruction that 18:12Z exhibited for the c ≥ 1 policy on the two-storey and
  tier families is the typical behaviour at production scale, not a constructed pathology.

**Verdict: SWITCHING PAYS at every μ\*** (frozen rule: rounds −10% or better, max d/d₀ ≤ 2, productions +5% or less).

| μ\* | R total | R median (min–max) | switched rounds median (max) | worst max_t d_t/d₀ | Σ_t d_t/d₀ median | productions / (r₂ − 1) | productions / 1.279r |
|---|---|---|---|---|---|---|---|
| neutral | 681,660 | 2,835 (904–6,930) | 0 | 1.000 | 140.60 | 1.477 | 1.409 |
| 0.05 | 35,367 (−94.8%) | 145 (96–246) | 4 (6) | 1.000 | 12.73 | 1.428 | 1.363 |
| 0.1 | 24,864 (−96.4%) | 105 (83–159) | 5 (6) | 1.000 | 10.77 | 1.426 | 1.361 |
| 0.25 | 16,789 (−97.5%) | 71 (62–95) | 6 (8) | 1.000 | 8.90 | 1.433 | 1.368 |

- Switching also *lowers* productions (−2.9% to −3.4%) and never lets d exceed d₀ in any block.
- Under switching, the number of switched rounds — the C of the switched process — is small and nearly constant:
  2–6 at μ\* = 0.05, 3–6 at 0.1, 4–8 at 0.25, across all 233 blocks and all three seeds.
- The floor r₂ − 1 is 1.2203 r over the corpus, reproducing the 1.220r of the 17:01Z entry independently.

**Anatomy of a switch** (exploratory, seed 1; [`data/switch_anatomy.txt`](data/switch_anatomy.txt)). The switched run
is a renewal process. Between switches μ_t decays from about 0.4 to μ\* (median gap 14 pair rounds at μ\* = 0.1,
21 at 0.05, 7 at 0.25). At μ\* = 0.1, a switched round removes a median 27.6% of the live rows, raises d by a median
factor 1.166 (max 1.291) and resets μ to a median 0.404 (min 0.247). Across μ\* = 0.05 / 0.1 / 0.25, max d_{t+1}/d_t is
1.382 / 1.291 / 1.166 and min post-switch μ is 0.220 / 0.247 / 0.313 (unchanged if the 10–14 switches followed by a
block round are evaluated at the next pair round). d still never exceeds d₀ because every epoch first shrinks d well
below it.

## 10. What this changes

- **For the 18:01Z bound.** D(μ\*, C) with a small constant C is false for the neutral policy on real data; the
  bound R ≤ C + O(μ\*⁻¹ log n) is vacuous there. The almost-everywhere Diophantine analogy fails for c ≥ 1 rounds
  in the way 18:12Z feared: c ≥ 1 selection depletes corner-adjacent mass and nothing in the neutral move set
  regenerates it.
- **The reformulation the data supports.** Read D for the *switched* process instead: a switched round is the
  regenerating move, each epoch is a run of balanced neutral rounds, and C = number of epochs is 3–6 at
  μ\* = 0.1 for n ≈ 0.9 M. The quantities to bound are then (i) the decay rate of μ under neutral rounds (it sets
  the epoch length) and (ii) the d-inflation of a switched round (≤ 1.291 at μ\* = 0.1, ≤ 1.382 at μ\* = 0.05 here),
  which together bound Σd. This is the question 18:01Z put to ChatGPT as "charging switched +1 atoms to later c = 2
  removals"; on Wikidata the charge is paid with room to spare (Σd/d₀ ≈ 10.8, productions below neutral).
- **On the ground (paper only).** Switched recompression at μ\* = 0.25 finishes a block in a median 71 synchronous
  rounds (3.6 log₂ n) for about 1.75 r productions, against Rauzy's 1.279 r sequential steps. Whether 71 rounds of
  O(d_t) scans beat the sequential count on ten workers is T15's pricing question; this record supplies the round
  count and the production overhead (+37% over 1.279 r) it needs.
- **Scope.** Itinerary bands, best-of-16 hash bipartitions (not conditional expectation), c ≥ 1 neutral policy
  as in `observable_recompression_check.py`; not the stretch criterion (T22). n is nearly constant, so growth of
  the switched C with n is untested here.

## 11. Exploratory comparison after freezing: the unrestricted policy

Not a frozen rule. The T14 record (PR #2912 at 30e84e93, `research/synthesis/band-neutral-recompression-wikidata/`,
bipartitions by conditional expectation) reports that unrestricted rounds, taking every P→Q atom, are also
band-neutral on all 233 blocks, in 23–27 rounds with 1.735r productions. To compare the policies under this
record's own bipartition rule, `T20_MUSTARS=1.01` switches every pair round
([`data/exploratory-unrestricted-summary.csv`](data/exploratory-unrestricted-summary.csv); across seeds 1–3,
productions/r ranges 2.0117–2.0147, productions/(r₂ − 1) ranges 1.6485–1.6510, median Σd/d₀ ranges 6.80–6.82,
and R ranges 38–43):

| policy (best-of-16 hash bipartitions) | R median (min–max) | R / log₂ n | max_t d_t/d₀ | Σd/d₀ median | productions / r | productions / (r₂ − 1) |
|---|---|---|---|---|---|---|
| neutral (c ≥ 1) | 2,835 (904–6,930) | 143 | 1.000 | 140.60 | 1.802 | 1.477 |
| switched μ\* = 0.1 | 105 (83–159) | 5.3 | 1.000 | 10.77 | 1.741 | 1.426 |
| switched μ\* = 0.25 | 71 (62–95) | 3.6 | 1.000 | 8.90 | 1.749 | 1.433 |
| unrestricted | 40 (38–43) | 2.0 | 1.000 | 6.81 | 2.012 | 1.649 |

- Under this bipartition rule, switching and unrestricted rounds form a trade-off. Unrestricted rounds are the
  fastest, at 40 rounds, but cost 16% more productions than switching. Switching at μ\* = 0.1 gives the fewest
  productions. No policy here lets d exceed d₀ on any block.
- T14's conditional-expectation bipartitions remove that trade-off for the unrestricted policy: 23–27 rounds and
  1.735r productions, which is fewer than any arm here. So the bipartition rule moves productions by about 0.28r
  in the unrestricted arm. The c ≥ 1 restriction is the obstruction to logarithmic rounds; the choice of
  bipartition decides the production overhead. Switching with conditional-expectation bipartitions was not run.
- With 18:25Z's capture bound (a quarter of the eligible mass per round, enforced by conditional expectation,
  gives R = O(μ\*⁻¹ log n) without D), these figures read as follows. D(μ\*, C) is false with any small C for
  neutral rounds on real data. It is unnecessary for the switched process. Its 2^C bound on max d is very loose:
  observed C ≤ 8 here, against an observed max d/d₀ of 1.

## 12. Independent pre-merge adversarial audit

Audited independently at PR #2921 head `4feb99fa` before integration (frozen §1–§7 and all committed data unchanged):

- Compiled `checker/windows.cpp` (`-std=c++17 -O2 -Wall -Wextra`, 0 warnings) and verified byte-for-byte agreement with
  `checker/reference.py` (using `observable_recompression_check.py`) across all 120 corpus runs, and verified
  `mulm`/`addm`/`cat` polynomial-hash arithmetic mod 2⁶¹ − 1.
- Verified `checker/summarise.py` reproduces `data/summary.txt` byte-for-byte; `summary.csv` (2,796 rows) has 0 capped
  runs and 0 `C010` mismatches against `data/neutral-mu-ppm-seed1.tsv.gz`; `data/trace-switched-seed1.csv.gz` (699 runs)
  has 0 rounds with `d_t > d₀`; `data/exploratory-unrestricted-summary.csv` (699 rows) matches the §11 table.
- Both frozen verdicts (**C SPREAD** and **SWITCHING PAYS** at μ\* = 0.05, 0.1, 0.25) hold across all 233 blocks and
  all three seeds.
- Corrected four prose/exploratory misquotes in §8–§11 (and in the delta and `results/T20/README.md`) discovered during
  audit: (1) `switch_anatomy.py:21` computes `(len(mus) - k) / len(mus)` (share of all pair rounds from first μ_t < 0.1
  onward: 98.2% min, 99.5% median), whereas the actual share of those remaining rounds staying < 0.1 in
  `neutral-mu-ppm-seed1.tsv.gz` is 96.8% min, 99.2% median; (2) switch-anatomy bounds now state μ\* = 0.1 explicitly
  with exact min/max (0.247 / 1.291, not "never below 0.25" / "at most 1.29") alongside μ\* = 0.05 (0.220 / 1.382) and
  0.25 (0.313 / 1.166); (3) §11 seed spread stated exactly rather than "to the third decimal"; (4) §8 notes 9 distinct
  columns across the 10 corpus entries.
