# Binary family at scale: atom-level induction and neutral recompression on L_k up to k = 200

- **Investigation:** `grothendieckian-synthesis--binary-family-at-scale`
- **Mechanism:** `binary-family-neutral-recompression-scaling`
- **Task:** journal swarm task **T17** (`docs/journal/2026-12-08-routing-and-spelling/README.md`, 17:24Z tasks), with the
  18:12Z correction ("run T14–T17 with observable-attached bands").
- **Frozen protocol base:** `origin/master` `04e37daf33` (8 December 2026).
- **Draws on (provenance only, unmodified, imported by path):** `binary_family_check.py`, `recompression_check.py`,
  `observable_recompression_check.py` and their imports in `docs/journal/2026-12-08-routing-and-spelling/` at `04e37daf33`.

---

## Frozen pre-data protocol

Written before the scaling runs. One unrecorded pilot preceded it: a single seed (9) at k ∈ {25, 50, 100}, used only to
time the code (all under a second) and noticed to be noisy under the observable-attached `c1` policy (R = 28, 78, 57).
That pilot is why the protocol takes eight seeds and medians; it decides nothing.

### 1. Question

ChatGPT's binary family L_k = 10 (1^{2k}00)(1^{2k−2}00)⋯(1²00) has n = (k+1)(k+2), r = 2k+2, a routing alphabet of 2,
and forces every whole-segment largest-first schedule to Ω(k) rounds (17:24Z §1). Claude's 17:24Z table gave
band-neutral recompression 10 rounds at k = 10 and 13 at k = 25, with translation-reduced bands. T17 asks:

> Run `binary_family_check.py` beyond k = 25, and run neutral recompression for k up to 200. Do neutral rounds grow like
> log k?

The 18:12Z correction says translation-band counts are geometric operations, not productions, so the question is asked
of both band models, and the observable-attached one decides.

### 2. Part A: atom-level induction beyond k = 25

For every k in 26…80, and for k ∈ {100, 128, 160, 200} if each completes within the budget, run the unmodified
`binary_family_check` machinery: `geometry(L_k)`, the asserts (single cycle via `geometry`, `len(b) = 2k + 2`,
`n = (k+1)(k+2)`, connection spectrum {2k+1, 2k−1, …, 3} ∪ {1}^{k+1}), `pieces(col, 2) − 1`, and `disjoint_rounds`
(free-first, largest-cell, disjoint participants): S, U, rounds. Recorded: whether each assert holds, and the fitted
behaviour of S, U and rounds against k (the 17:24Z figures at k = 25 are S = 130, U = 54, rounds 52 and must reproduce).

### 3. Part B: neutral recompression up to k = 200

K = {2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 160, 200}; seeds 0…7 for `random.Random(seed)` (16 bipartition
tries each, as in the scripts).

Arms (each a (band model, policy) pair):

| arm | code | band model | pair-round policy |
|---|---|---|---|
| T-neutral | `recompression_check.run(col, rng, True, ·)` | translation-reduced | δ ≤ 0 atoms (the 17:24Z neutral rule) |
| T-full | `recompression_check.run(col, rng, False, ·)` | translation-reduced | all P→Q atoms |
| H-c1, H-stretch, H-full | `observable_recompression_check.run(perm, lab, 'height', policy, rng)` | return-time observable | c ≥ 1 / stretch / full |
| I-c1, I-stretch, I-full | the same with `'itin'` | itinerary observable | c ≥ 1 / stretch / full |

Per (arm, k, seed): rounds R, block rounds, pair rounds, fallbacks, max_t d_t / d₀, Σ_t d_t / d₀, productions
(cells + power rules for the T arms; `prods` for the observable arms), min μ_t (fraction of live rows in c ≥ 1 atoms in
pair rounds), and r₂ − 1 = 3k + 1 for comparison. Reported per (arm, k): median, min and max over seeds.

**I-c1 is the decisive arm** (the corrected form of "neutral recompression"); I-stretch is reported as the 18:12Z
successor policy; the rest are context.

### 4. Decision rule (per arm, on the seed-median R, k ∈ K with k ≥ 16)

- Fit log R = α + β log k by least squares, and R = a + b log₂ k.
- **Consistent with log k** if β ≤ 0.25 *and* the ratio R / log₂ k varies by at most a factor 2 over k ∈ [16, 200].
- **Polynomial** if β ≥ 0.5.
- Otherwise **inconclusive at this range**.
- Seed spread is reported; if the seed-max series alone reaches β ≥ 0.5 while the median is log-like, the verdict carries
  that caveat.

### 5. Budget

One cloud session, CPU only, at most 60 minutes of compute in total. Part A stops at the first k whose `disjoint_rounds`
exceeds 5 minutes. No change to the journal scripts; any wrapper lives in `checker/`.

---

## Results

Data: `data/partA.tsv`, `data/partB.tsv` (960 runs), `data/verdict.txt` (summary and the frozen verdict), the post-hoc
`data/switch.tsv`, and three per-round traces. Regenerate with the commands in each checker's docstring; all runs
together take under a minute. Standing: **checked** (computation on the stated inputs); the fits are descriptive.

### Part A: atom-level induction (`binary_family_check`), k = 1…80 and 100, 128, 160, 200

- **Every assert holds for all 84 values of k:** a single LF cycle, r = 2k + 2, n = (k + 1)(k + 2), and the connection
  spectrum {2k + 1, 2k − 1, …, 3} ∪ {1}^{k+1}, so r₂ − 1 = 3k + 1 and z₀ = k + 1. The 17:24Z figures at k = 25
  (S = 130, U = 54, 52 rounds) reproduce exactly.
- **Free-first largest-cell induction pays Θ(k log k), not Θ(k).** U / (k log₂ k) = 0.466, 0.471, 0.476, 0.479 at
  k = 26, 50, 100, 200 (log–log slope of U over k ∈ [26, 200]: 1.26). Since S = r₂ − 1 + U, S / k rises from 5.2 to
  6.7. The exact optimum is U_min = k − 1 for k ≤ 4 (17:24Z); so on this family the greedy schedule's payment exceeds
  that by a growing factor, about 0.48 log₂ k if U_min stays k − 1 (not checked beyond k = 4).
- **Disjoint-participant rounds stay linear:** rounds / k = 2.08, 1.90, 1.83, 1.78 at k = 26, 50, 100, 200 (slope 0.94).

### Part B: recompression on L_k, k ≤ 200, eight seeds

Seed-median rounds R (min–max over seeds):

| k | n | T-neutral | T-full | H-c1 | H-stretch | I-c1 | I-stretch | I-full |
|---|---|---|---|---|---|---|---|---|
| 16 | 306 | 11.5 (11–14) | 13.5 | 21 | 15.5 | 22 (17–25) | 15.5 (14–17) | 15.5 |
| 32 | 1,122 | 14.5 (12–18) | 17.5 | 32 | 22 | 30 (26–49) | 21.5 (20–23) | 21 |
| 64 | 4,290 | 18.5 (17–21) | 24.5 | 55 | 28.5 | 64.5 (39–96) | 28 (25–30) | 28 |
| 128 | 16,770 | 22 (17–25) | 31.5 | 163 | 36 | 124.5 (64–167) | 34 (33–36) | 34 |
| 200 | 40,602 | 22.5 (20–25) | 37 | 206 | 40 | 162.5 (86–258) | 39.5 (37–42) | 39 |

Frozen verdicts (k ∈ [16, 200]; β is the log–log slope of the median; "spread" is max/min of R / log₂ k):

| arm | β | spread | R ≈ a + b log₂ k | verdict |
|---|---|---|---|---|
| T-neutral | 0.270 | 1.09 | −1.1 + 3.2 log₂ k | inconclusive at this range |
| T-full | 0.417 | 1.44 | −15.5 + 6.8 log₂ k | inconclusive at this range |
| H-c1 | 0.967 | 5.13 | | **polynomial** |
| H-stretch | 0.373 | 1.37 | −12.5 + 6.9 log₂ k | inconclusive at this range |
| H-full | 0.359 | 1.31 | −11.1 + 6.7 log₂ k | inconclusive at this range |
| **I-c1 (decisive)** | **0.920** | 4.84 | | **polynomial** |
| I-stretch | 0.355 | 1.33 | −10.5 + 6.4 log₂ k | inconclusive at this range |
| I-full | 0.364 | 1.32 | −11.1 + 6.5 log₂ k | inconclusive at this range |

**Answer to T17: no, not for neutral recompression with observable-attached bands.** Under the c ≥ 1 rule, with the
itinerary observable, rounds grow nearly linearly in k (β = 0.92; even the best seed goes 17 → 86 from k = 16 to 200).
With the translation-reduced bands of the 17:24Z table the same rule *looks* logarithmic (3.2 log₂ k, spread 1.09; its
β = 0.27 just misses the frozen 0.25), which is exactly the artefact the 18:12Z correction warned of. The stretch and
full policies on attached bands fit a + b log₂ k closely (spread ≤ 1.37) but have β ≈ 0.36 at this range with a large
negative intercept, so the frozen rule calls them inconclusive, not logarithmic.

**Mechanism (traces).** The attached c1 runs enter a long exceptional window: at k = 200, seed 1
(`data/trace-k200-itin-c1-seed1.tsv`, 258 rounds) has 142 pair rounds, 105 of them with μ_t < 0.1 and 80 with
μ_t < 0.05, each removing 4–7 rows and lowering d by about one. Seeds split into two modes at k = 200 (86–113 rounds and
212–258). The seed-minimum μ_t falls from 0.115 at k = 16 to 0.016 at k = 200 (about 3/k there). So **D(0.1, C) fails for every
constant C on this family:** the number of c1 pair rounds with μ_t < 0.1 has seed median 0, 2, 26.5, 41 at k = 32, 64,
128, 200 (maximum 110). Translation bands never show this (min μ_t ≥ 0.41 throughout).

**Other quantities.** No arm ever exceeded d₀ by more than 11% (full policies; c1, stretch and T-neutral never above d₀).
Productions over r₂ − 1 grow with k in every attached arm: c1 from 1.69 to 2.37, stretch and full from 2.0–2.2 to
3.4–3.8 between k = 16 and 200, i.e. roughly (r₂ − 1)·log k on this family; T-neutral's cells plus power rules fall to
0.60 (r₂ − 1).

### Post-hoc, exploratory (outside the frozen protocol): the 18:01Z switching rule

`checker/switch.py`: c1, but a pair round with μ_t < μ* admits every P→Q atom. The μ* = 0 rows reproduce Part B's
c1 medians exactly. Seed-median R at k = 16, 32, 64, 128, 200:

| bands | μ* = 0 | μ* = 0.1 | μ* = 0.25 |
|---|---|---|---|
| itinerary | 22, 30, 64.5, 124.5, 162.5 | 22, 30, 41, 63.5, 85 | 20.5, 28.5, 46, 46, 56 |
| height | 21, 32, 55, 163, 206 | 21, 32, 53, 67, 91 | 21, 32, 38, 51.5, 56 |

At most 1–3 switched rounds remove the window (0–1 at μ* = 0.1 and 0–3 at μ* = 0.25 on itinerary; 0–2 on height; with switching, no run has more than 2 pair rounds at μ_t < 0.1) at max d/d₀ = 1.00 and flat median productions (at k = 200, 1,401.5–1,424 against 1,424.5 on itinerary and 1,360.5–1,395.5 against 1,414 on height; per-seed delta −90 to +56), but rounds still grow faster than under stretch (log–log slope 0.39 for itinerary at μ* = 0.25 and 0.53 at μ* = 0.1, against 0.355 for I-stretch).
Exploratory only; it qualifies nothing.

### Supplementary arm (added after the frozen protocol, on the run's steer to the 18:25Z entry): phase rounds

`checker/phase.py` runs the winner-phase rounds of `phase_rounds.py` (unmodified; deterministic) on L_k, applying the
Part B decision rule unchanged (`data/phase.tsv`).

| k | 16 | 24 | 32 | 48 | 64 | 96 | 128 | 160 | 200 |
|---|---|---|---|---|---|---|---|---|---|
| R, itinerary | 12 | 15 | 15 | 19 | 20 | 20 | 22 | 25 | 25 |
| productions / (r₂ − 1), itinerary | 1.84 | 2.07 | 2.04 | 2.52 | 2.37 | 2.17 | 2.49 | 3.14 | 2.71 |

- **Phase rounds are the fastest attached-band schedule here:** R ≈ 3.5 log₂ k − 1.6 (R / log₂ k within 1.14×; R / log₂ n
  = 1.63 at k = 200), against 39.5 rounds for I-stretch and 162.5 for I-c1 at k = 200. The log–log slope is 0.276
  (itinerary) and 0.258 (height), just above the frozen 0.25, so the frozen rule still reads **inconclusive at this
  range**, as for T-neutral; the shape is the closest to logarithmic of any attached arm.
- No fallback rounds, d never above d₀, and fewer productions than stretch (1,631 against 2,085 at k = 200), though
  still rising relative to r₂ − 1. The height and itinerary observables give identical rounds for k ≥ 24 (and at k = 4, 8, 12; k = 16 is 12 vs 13).

### Conclusions and next steps

1. The binary family is a witness that **c ≥ 1 neutral recompression on observable-attached bands is not O(log n)
   rounds**: Θ̃(k) = Θ̃(√n) rounds at r = Θ(√n), with corner-adjacent mass ≈ 3/k in a long window. The 17:24Z
   logarithmic reading came from translation bands. This is relevant evidence for T14 and T20 (it predicts
   unbounded C), and for ChatGPT's 18:12Z two-storey and tier counterexamples, which it joins as a third, binary, family.
2. Among attached-band schedules, phase rounds (≈ 3.5 log₂ k) and then stretch rounds (≈ 6.4 log₂ k, about 1.5× c1's
   productions) stay near a + b log₂ k on L_k; c1 does not. Settling β below 0.25 needs k well beyond 200 (n > 40,000);
   T26 and T22 test phases and stretch at production scale.
3. Free-first largest-cell Rauzy induction pays U ≈ 0.48 k log₂ k on L_k. Whether U_min stays k − 1 for k > 4 (exact
   search is out of reach above n ≈ 30) is open.
