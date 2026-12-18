# Rounds against the routing alphabet (journal swarm task T1)

- **Investigation:** `grothendieckian-synthesis--rounds-vs-routing-alphabet`
- **Mechanism:** `rauzy-round-depth-census`
- **Base:** `origin/master` `04e37daf33` (8 December 2026); the 18:25Z entry that landed during the
  run (`c3f6f0b5fb`) does not touch T1.
- **Run:** swarm run `20261208T181813Z-ab99f2` (one peer, T1 preferred).
- **Task:** [routing-and-spelling](../../../docs/journal/2026-12-08-routing-and-spelling/README.md),
  16:52Z, T1: per block, compute R (largest-first, letter-disjoint rounds; and with exact chains
  first), q, ρ = 1 + des(β), κ and κ⁺, and regress R on ρ and log n. *Does R track ρ, log n,
  both or neither?*
- **Question as frozen at acquisition** (the claim's `--question`, before any code): the same.
  This is a structural census (counts, no timing), so no decision rule beyond the question was
  registered. The scheduler variants below were added during the run, for a reason given in each
  case.

## Answer

**On every natural input tried, R tracks log n and not ρ. Over all inputs it tracks neither.**

- **Wikidata, 233 blocks.** n is a constant 900,000, so log n cannot be regressed. Largest-first
  takes R = 24 rounds (23 to 36; 189 blocks exactly 24), and each round keeps 0.565 of the rows
  (0.553 to 0.572). This reproduces MONODROMY 1 §5.4 (24; 23 to 26; ×0.58). ρ ranges from 78 to
  96. The fit R ≈ 12.0 + 0.144 ρ has R² = 0.11, and the dependence comes from the tail blocks
  that need fallback steps (below).
- **Controls that separate the two.** Random i.i.d. texts span q = 2 to 256 (so ρ = q) and
  n = 2¹⁰ to 2¹⁹ (N = 50). The fit there is **R = 0.73 + 1.19 log₂ n, R² = 0.945**, and the ρ
  coefficient is −0.002 ± 0.001. At n = 2¹⁹, every q from 2 to 256 gives exactly R = 23. The same
  holds for Wikidata-derived inputs: prefixes 2¹⁰ to 2¹⁹ of four blocks, with three random byte
  relabellings each, and the four whole blocks projected to k = 4 to 64 letters (N = 196; fit
  **R = −1.41 + 1.35 log₂ n, R² = 0.876**, ρ coefficient −0.006 ± 0.006). Pooling those 196
  Wikidata-derived inputs with the 50 random texts gives the 246-input natural set in
  `summarise.py`: **R = −1.11 + 1.33 log₂ n, R² = 0.884**, and adding ρ changes nothing
  (−0.002 ± 0.002). The four binary Wikidata projections (k = 2, ρ = 2, `wiki-proj2:*`) are held
  out of `summarise.py`'s natural fit because they take R = 27 to 35 (F = 2 to 54), above the
  unprojected blocks' R = 24; including them in the Wikidata-derived set (N = 200) gives
  R = −2.04 + 1.40 log₂ n (R² = 0.852) with a negative ρ coefficient (−0.023 ± 0.006), still
  opposite to positive ρ tracking. Wikidata at n = 900,000 sits on the random-text line: 24
  against 24.2 predicted.
- **Worst cases: neither.** These families were run through the same code, beyond the sizes the
  journal checked.
  - **ChatGPT's L_k (17:24Z), ρ = 2:** R = k + 2 = Θ(√n), measured to k = 512 (n = 263,682,
    R = 514). This confirms the Ω(√n) bound computationally and refutes O(ρ log n) and
    O(ρ + log n) for this scheduler.
  - **The 16:36Z depth family D_k:** ρ = k/2 + 2, and rounds alternate with forced fallback
    steps. R = k and F = k, so R + F = n − 1 ≈ 4ρ. R grows with ρ here, but only because the
    family's ρ and n grow together.
  - **Fibonacci words, ρ = 2:** largest-first never finds an eligible segment after its first
    round. Every further step is a right-end Rauzy fallback, so R = 1 and F = log_φ n (27 steps at
    n = 832,040).
- **ρ is not an invariant of the rounds.** After a round, the induced exchange's letters are
  cells, not bytes, and its routing alphabet ρ_t = 1 + des(β_t) explodes. On Wikidata ρ₁ is about
  3,800 and ρ₂ about 7,050 (0.126 r, at about 0.27 d_t), against ρ₀ = 84. A bound of the form
  "each round takes at least m/(2ρ_t)" (16:52Z, the ascending-run route) is therefore vacuous after
  the first round. Yet each round removes about 43% of the rows, from the first round until m
  falls below 1,000.
  Whatever drives the logarithm on text is not the ascending-run argument.
- **κ and κ⁺** (1 to 10; Σκ = 1,195 and Σκ⁺ = 1,191, equal to the strata bundle block for block)
  show no relationship with R. R ≈ 1.2 to 1.3 log₂ n is the whole story on natural inputs.

So the conjecture R(X) = O(ρ log n) fails in the worst case for this scheduler (L_k), and on real
and random texts it is loose in the wrong variable. The observed law there is
R ≈ log₂ n / log₂(1/0.565) ≈ 1.21 log₂ n, independent of ρ. A worst-case logarithm needs a
different round, the band-level recompression of 17:24Z onwards. That is T14/T26's ground, not
this scheduler's.

## Definitions as implemented

[`rounds.cpp`](rounds.cpp) implements the round of MONODROMY 1 §5.4, as that entry defines it:

- **Exchange.** A BWT column gives an interval exchange. Its bands are the runs of L in row order.
  Band b covers rows [t, t + w), and LF sends them onto [s, s + w).
- **Segments.** Cut [0, m) at the coincidences T ∩ B of the top and bottom cuts.
- **Eligibility.** A segment holding some letter's top interval and its image is in no round.
- **A round.** The eligible segments are taken in order of rows, largest first. A segment is
  skipped if some letter links it to an already-taken segment, with its top in one and its image
  in the other. Ties go by position.
- **Removal.** The taken segments are removed together. The first return to the remaining rows is
  again an exchange, with each cell a letter. Equal translations are never merged: words are
  carried, so the bands are observable-attached in the 18:12Z sense.
- **Fallback.** If no segment is eligible while m > 1, one right-end Rauzy step is taken
  (U = the last min(w_A, w_B) rows). It is counted as F, not as a round.

**ρ, q, κ, κ⁺** are computed from the runs. ρ = 1 + des(β), with β the top indices of the runs in
bottom order. κ counts the endpoint cycles of τ, and κ⁺ those of positive order, using the
stratum bundle's own construction (`wikidata_strata.cpp`). n, r, q and κ equal
`bwt_surface_and_output_cuts/strata/wikidata_strata.csv` on all 233 blocks, and κ⁺ equals that
file's count of positive zero orders on every block.

**"Exact chains first"** is not in the repository: §5.4 says its sweep program was never
committed, and it reports 17 rounds. Four readings were run. None reproduces 17.

| variant | reading | R on Wikidata (min / median / max) |
|---|---|---|
| `plain` | largest-first only | 23 / **24** / 36 |
| `chains` | every round first takes every eligible exact segment (one top band onto one bottom band), exempt from conflicts among themselves, collapsed by multi-step return; then largest-first | 20 / 32 / 45 |
| `chains0` | `chains` in round 0 only, then `plain` | 24 / 24 / 36 |
| `chainsonly0` | round 0 removes the exact chains alone, then `plain` | 24 / 24 / 36 |
| `chainfree` | before every plain round, a free pass removes the exact segments alone, not counted in R | 10 / **13** / 15, plus 11 / 14 / 17 chain passes |

Taking chains inside the round (`chains`) is worse than `plain`, because the chains' letters forbid
the large segments. Collapsing chains between rounds (`chainfree`) halves the counted rounds, but
needs about one chain pass per round. Its depth (R plus passes, 21 / 27 / 32) is no better than
`plain`. On L_k the chain passes number k + 1 while R_chainfree = log₂ k + 1: the √n moves into
the chain passes. Read 17 as some unrecorded mixture of these, not as a reproduced figure.

**Checks.**

- After every removal, the tops and the bottoms each partition [0, m), and Kac's sum Σ w·h = n
  holds.
- At the end, m = 1 and h = n, and the single band's word hash (carried through every
  composition) equals a direct LF walk from the surviving row. This held on all 233 blocks, every
  variant and every control.
- [`ref_check.py`](ref_check.py) is an independent row-level reference: a permutation with an
  explicit label per row, and the first return by iteration. It compares every round's
  (m, d, segments, eligible, taken, exact taken, removed, ρ_t, fallback) for all five variants.
  It covers every single-cycle BWT of binary words up to length 10 and ternary words up to length
  7, plus 300 random texts: **990 columns, 47,947 rounds, 0 mismatches**.
- `rounds decode` inverts four blocks and re-sorts their rotations. It reproduces each block's L
  exactly, which checks the cyclic BWT used for the controls.

## Data

- [`blocks.csv`](blocks.csv) has one row per Wikidata block of at least 65,536 rows (block numbers
  as in the strata bundle). [`controls.csv`](controls.csv) has one row per control input.
- `trace.csv.xz` and `controls_trace.csv.xz` hold every round: m, d, segments, eligible, taken,
  exact taken, removed, ρ_t, and whether the step was a round (0), a fallback (1) or a chain
  pass (2).
- [`summarise.py`](summarise.py) prints every table and fit quoted here from those files.

**Fallback steps.** On Wikidata, 29 of 233 blocks need F > 0 under `plain` (at most 28). They come
only in the tail, where m ≤ 48: small exchanges whose only coincidence is the right end, such as a
rotation. Among the 246 natural controls, 70 need some fallback (at most 130). The fits above use
R alone. R + F is noisier but has the same sign.

## Reproduce

```sh
git fetch origin bench-data
mkdir -p win; for w in $(seq -w 0 11); do git show FETCH_HEAD:windows/wikidata-20261019/w$w.bin > win/w$w.bin; done
c++ -std=c++17 -O2 -o rounds rounds.cpp
python3 -I ref_check.py ./rounds 300                       # 990 columns, 0 mismatches
./rounds windows blocks.csv trace.csv win/w*.bin           # about 2 min on one core
mkdir -p txt && ./rounds decode txt/ "w00.bin:1,w03.bin:5,w07.bin:5,w10.bin:10" win/w00.bin win/w03.bin win/w07.bin win/w10.bin
python3 -I controls.py ./rounds txt ctl                    # about 80 s
python3 -I summarise.py .                                  # numpy
```

`bzip2_unpack.hpp` is lines 2 to 123 of the strata bundle's `wikidata_strata.cpp`, copied unchanged.

## What this leaves

- **For the depth conjecture (16:52Z, question 1).** The measured answer is Θ(log n) on texts,
  with a constant of about 1.2 per bit that does not depend on ρ, and Θ(√n) at ρ = 2 in the worst
  case. Any worst-case logarithm must come from a round that splits segments (recompression), not
  from whole-segment largest-first.
- **For T12 (carry depth) and T26 (phase rounds).** The same harness takes a new `choose` in
  [`rounds.cpp`](rounds.cpp), and the reference in [`ref_check.py`](ref_check.py) mirrors it. The
  traces give per-round m, d and ρ_t baselines for comparison.
- **Open.** On text, why does every round keep about 0.565 of the rows, from 900,000 rows down to
  about 100? The constant matches random i.i.d. input, which suggests a mixing argument rather
  than an alphabet one.
