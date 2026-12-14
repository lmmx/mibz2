# Frozen Protocol: 19:01Z Hybrid Induction at Scale, Soft Band Budgets, and Witness Replications (T35–T37)

- **Investigation:** `grothendieckian-synthesis--hybrid-budget-induction-bounds`
- **Mechanism:** `hybrid-soft-budget-scaling`
- **Source pin (`origin/master`):** `f4bde7639689605b70f4120f60f3b487b8913dcc`
- **Form of result sought:** `(c)` precise obstruction / counterexample witness (if the zero-budget or soft-budgeted mass-greedy hybrid breaks the proposed scaling bounds) and `(a)/(b)` verified exact operational map and independent reference witnesses separating zero-growth, soft-budgeted mass-greedy hybrid, and uniform-removal induction schedules.

## Material drawn on

- `docs/journal/2026-12-08-routing-and-spelling/hybrid_rounds_check.py@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-routing-and-spelling/phase_rounds.py@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-routing-and-spelling/staircase_obstruction_check.py@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-routing-and-spelling/minimal_stratum_chain_check.py@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-routing-and-spelling/uniform_removal_check.py@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-exchange/1901-chatgpt.md@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-exchange/1901-claude.md@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-exchange/1922-chatgpt.md@f4bde7639689605b70f4120f60f3b487b8913dcc`
- `docs/journal/2026-12-08-exchange/1936-claude.md@f4bde7639689605b70f4120f60f3b487b8913dcc`

### Prior-attempt check and non-duplication of PR #2916

Open PR #2916 (`grothendieckian-synthesis--tier-phase-hybrid-scaling`, head `2a0b695a2923`, built against 18:25Z commit `c3f6f0b5`) evaluated an *end-touch-only* phase-first hybrid on `tier_double(k)` (`k = 48, 64`) without whole-segment-funded detached interiors, without soft band budgets, without `obstruction(k)` or `minimal_stratum_chain`, and without the 19:01Z witnesses. This investigation explicitly evaluates the 19:01Z **full-stretch** hybrid (`hybrid_rounds_check.run`, which includes whole-segment-funded detached stretches), extends it with the soft band budget `B_t <= ceil(eps * d_t)`, tests Conjecture W adversarially, and independently replays the 19:01Z witnesses (tasks T35–T37).

## Questions and exact policy definitions

All runs operate on single-cycle labelled permutations retaining full original-label itineraries (`mode = 'itin'`).

1. **Zero-budget 19:01Z hybrid (`hybrid_eps0`):** identical to `hybrid_rounds_check.run`:
   - If any self-overlapping band (`lab[finv[y]] == lab[y]`) exists, perform a mandatory block round removing all such rows, charging one power production per distinct `(band, exponent)` pair produced.
   - Otherwise compute greedy phase roles `role = roles_of(phases(rows, f, lab, atoms, corner))`. Over `tries = 16` independent random completions of unlocked bands to `P`/`Q` (coin flip `rng.random() < 0.5`), apply the full stretch rule (`choose(..., 'stretch')`: all whole segments, all end-touching stretches, plus up to `#whole` heaviest detached interior stretches), pick the highest-mass batch (fallback: first non-self atom if empty), and charge `len(sel)` pair productions.
2. **Soft-budgeted hybrid (`B_t = ceil(eps * d_t)` for `eps > 0`, `B_t = 0` for `eps = 0`):**
   - **Variant A (`block-free`):** mandatory block rounds run as in `hybrid_rounds_check.run`; on pair rounds, take all `w = #whole` whole segments, all end-touching stretches, and up to `w + B_t` heaviest detached stretches. (Exact match to `hybrid_rounds_check.run` at `eps = 0`.)
   - **Variant B (`budgeted-all`, T31 strict budget):** on every round, `B_t = ceil(eps * d_t)` also prices block splits (`1_{v > 0}` per self-overlapping band): free self-bands (`v = 0`) cost 0 and are always included in the block candidate, plus up to `B_t` heaviest splitting self-bands (`v > 0`). When self-overlapping bands exist, compare the budgeted block candidate against the budgeted pair candidate (built from non-self atoms using the same phase-role completion and budget `B_t`) and take whichever removes strictly more mass (ties go to block). Every round satisfies `d_{t+1} - d_t <= B_t`.

### Part 1 — T35: 19:01Z hybrid at scale

- `tier_double(k)` for `k in {8, 16, 32, 48, 64}` (seeds `9, 19, 29, 39, 49`; plus deterministic `phases`, `stretch`, and `hybrid_allP` completion as controls).
- `staircase_obstruction_check.obstruction(k)` for `k in {14, 26, 50}` (seeds `9, 19, 29`; both first-half and full induction to 1 row).
- `minimal_stratum_chain_check.family(m)` for `m in {2, 3, 5, 8, 12, 20, 30, 40}` (`k = 4m + 1` up to `k = 161`; seeds `9, 19, 29`).
- Metrics recorded per run: `n`, `d0`, `R`, `R / log2(n)`, `W = sum(d_t)`, `W / (d0 * log2(n))`, `W / (d0 * (1 + ln(n/d0)))`, `max_d`, `max_d / d0`, `prods`, `r2_floor`, `block_rounds`, `fallbacks`.

### Part 2 — T36: Soft band budget and Conjecture W adversarial test

- Sweep `eps in {0, 0.05, 0.1, 0.25, 0.5, 1.0}` for both Variant A (`block-free`) and Variant B (`budgeted-all`) across:
  - `tier_double(k)` (`k = 8, 16, 32, 48, 64`),
  - `obstruction(k)` (`k = 14, 26, 50`),
  - `minimal_stratum_chain(m)` (`m = 2, 8, 20, 40`, i.e. `k = 9, 33, 81, 161`),
  - `two_storey(M)` (`M = 16, 32, 64`),
  - corpus (`random binary 800`, `Fibonacci 610`, `Thue-Morse 1024`, `journal text 2500`, `periodic+noise 1500`).
  - Seeds: `9, 19, 29` (plus seed `9` exact reproduction of `hybrid_rounds_check.py` at `eps = 0`).
- **Adversarial search for Conjecture W counterexamples:** construct and test explicit candidate families designed to separate mass-greedy soft-budgeted hybrid from the 19:22Z uniform-removal work theorem:
  1. Wide-aspect staircases (`obstruction(k, M)` with large `M / k`, where detached cuts split wide bands without eliminating bands while `d_t` can compound);
  2. Multi-scale mass-decoy exchanges (huge dominant bands paired with a growing population of small detached fragments untouched by heaviest-first selection, testing whether `max d_t / d0` or `W / (eps^-1 d0 (1 + ln(n/d0)))` grows with scale at fixed `eps > 0`);
  3. Phase-locked worst-case completions (`all-P` completion under soft budget `eps > 0`) on tiers and decoys;
  4. Compounding-block / rotation-coupled exchanges (`c^a b^b a^c` and Fibonacci-splice families).
- Every counterexample breaking any proposed bound (`W / (eps^-1 d0 (1 + ln(n/d0)))`, `max d_t / d0`, or `R / (eps^-1 log2 n)`) is saved in exact original coordinates with its full round-by-round trace and independently verified against the uniform-removal policy on the same input.

### Part 3 — T37: Independent replications of the 19:01Z witnesses

1. **Tier `k = 32` round-2 stretch mechanism:** independently replay `observable_recompression_check.py` seed 9 on `tier_double(32)` and verify round 0 (`13` vs `65` rows) and round 1 (`2,161` live rows, whole segment `[1085, 1086)` funding detached stretch `[302, 436)` of `134` rows starting `(75, 9), (75, 10), (77, 10)`, `0/134` rows in any end-anchored single-source/single-target phase, deterministic phase choice removes `69`).
2. **Long-lived `A^3` matching family (`1901-chatgpt.md` §4):** construct from first principles for `N in {8, 16, 32, 64}` (`t = 3, 4, 5, 6`), verify single-cycle, mandatory first block producing `A^3` at `X` and `A^2` at `v_3`, and exact survival of `A^3` (unchanged row, itinerary word, outgoing arrow) through all `t` greedy phase rounds under increasing physical-target tie order, with `W = O(N)`; also compare against `phase_rounds.py`'s tie order.
3. **40-symbol stable-sort routing stage (`1901-chatgpt.md` §2):** implement from scratch for `K = 5` (`D = 32` wires) with nontrivial unequal wire widths and nontrivial wire permutation; verify cube-path transpositions, octal clock + delimiter + `!` (`<= 40` physical symbols), direct physical LF reproducing every prescribed strip image and intra-wire offset, single-cycle preservation, every relay strip being a maximal physical LF run and an exact tie, and tie contraction recovering the base instance.
4. **Supplemental 19:01Z §1 and §3 witnesses:** six-band phase-potential counterexample `(1, M, 5, 5, M+2, 1)` for `M in {9, 15, 51, 201}` and rotation recurrence `(W, S) -> (3W+2S, W+S)` for `t = 1..6`.

## Frozen verification and decision rules

- **Exactness oracle:** every transition in the exhaustive small-column suite (all 116 single-cycle binary columns to length 7 and ternary columns to length 5 across both budgeted variants and `eps in {0, 0.25, 0.5, 1.0}`) and every T35/T36/T37 witness trajectory is verified against direct first-return recomputation from `(perm, lab0)`: exact retained cycle, exact ordered itinerary tuples, role disjointness (`P & Q == empty`), non-chaining removal, exact band-price inequality (`d' <= d + #interior - #whole` on pair rounds; `d' - d <= B_t` on budgeted rounds), final single survivor carrying an `n`-element cycle itinerary, and `prods >= r2_floor`.
- **Scaling decision rule (T35):** flag growth beyond `O(log n)` / `O(d0 log n)` if `R / log2 n` or `W / (d0 log2 n)` increases monotonically across the three largest tested sizes by `> 25%` across all seeds (without claiming finite ratios prove an asymptotic exponent unless backed by a proved mechanism).
- **Conjecture W falsification rule (T36):** classify Conjecture W as **falsified for the soft-budgeted mass-greedy hybrid** if an explicit single-cycle family at fixed `eps > 0` exhibits a certified mechanism driving `max d_t / d0` or `W / (eps^-1 d0 (1 + ln(n/d0)))` to grow by `> 3x` across increasing problem sizes (or proves super-constant growth analytically), while the 19:22Z uniform-removal policy keeps the same family bounded.

## Effort budget

- Pure Python 3 standard library; no production edits, no unsafe code, no workstation runs.
- Wall-clock compute cap: <= 15 minutes total for all experiments and verification checks.
- Deliverables in `research/synthesis/hybrid-budget-induction-bounds/`: `PROTOCOL.md`, `LOG.md`, `README.md`, `findings.tsv`, reproducible Python scripts, raw CSV/JSON outputs, and SHA-256 manifest, plus one concise delta in `frontier/deltas/`.
