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

(pending)
