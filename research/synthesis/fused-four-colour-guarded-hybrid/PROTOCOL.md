# Protocol: Fused Four-Colour Rounds and the Two-Threshold Deterministic Guard (T46 + T49)

**Investigation:** `grothendieckian-synthesis--fused-four-colour-guarded-hybrid`
**Mechanism:** `four-colour-fused-two-threshold-guard`
**Base commit:** `e4430f837a2a74eb1d6205887c847806998c09f5`
**Sources drawn on:**
- `docs/journal/2026-12-08-exchange/1943-chatgpt.md` (§1, §3, §4)
- `docs/journal/2026-12-08-exchange/1943-claude.md` (§1)
- `docs/journal/2026-12-08-routing-and-spelling/band_graph_degeneracy_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/hybrid_rounds_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/staircase_obstruction_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/minimal_stratum_chain_check.py`
- `docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py`

## 1. Research Questions

1. **T49 Exact Replications and Adversarial Structural Checks:**
   - **Pure-round rate optimum (`bbca`):** On the single-cycle length-4 BWT column `bbca` (cyclic band word `A, A, B, C`), does exact enumeration over all band bipartitions and the power round prove max uniform per-row removal probability `p = 1/4` (and `1/3` on the 3-cycle `abc` / rotation-by-1 of length 3)?
   - **Rotation-by-1 under cap alone:** On rotation by 1 (`f(x) = (x+1) mod n`, cyclic band word `A^{n-1}B`), does repeatedly taking the single pair preceding the composite ending in `B` stay legal with `d_t = 2 <= 5 d_0` for `R = n - 1` rounds (`n in {8, 16, 32, 64, 128}`), and does the two-threshold guard compress the same inputs in `O(log n)` rounds?
   - **Exhaustive ternary columns through length 8 (all 1,315 single-cycle columns, 7,890 colour cuts) + exhaustive binary columns through length 12 (all 745 single-cycle columns, 4,470 colour cuts):**
     - Is the undirected band graph always 3-degenerate (peeling min-degree <= 3), yielding a proper 4-colouring?
     - Does `2K + ell <= 2 d_t` hold on every cut, where `K` is the number of maximal contiguous (in current row order, joining across common cuts) eligible `P -> Q` components and `ell` is the number of self-overlapping bands?
     - Does the two-pass execution (selected powers first preserving old band names, then selected `P -> Q` pair components) produce the exact same surviving rows, induced permutation, and flattened itineraries as single-pass `induce(rows, f, obs, U_pow | U_pair)`, with zero chaining inside `U_pair` after Pass 1?
     - Does the actual band count delta satisfy `d' - d_t <= k_pair + k_pow <= ceil(eps * d_t)` under both coalesced itinerary bands (`itin`) and finer derivation-token bands (`deriv`)?
     - Does the analytical marginal per-row removal probability over the 6 balanced colour cuts and shifted unit-grid sampling equal `eps / 3` identically for every self and non-self row?
     - Does the 6-cut deterministic fallback always exist and clear the active guard threshold on every state?

2. **T46 Fused Rounds and Two-Threshold Deterministic Guard at Scale:**
   - **Policies compared** (on identical inputs and seeds, `eps in {1.0, 0.5, 0.25}`):
     1. `hybrid`: unmodified 19:01Z hybrid (greedy phase roles + best of 16 random bipartition completions + full stretch rule; full block round when self-atoms exist).
     2. `allP_hybrid`: 19:36Z adversarial all-`P` unlocked completion of the hybrid.
     3. `fused_rand`: 19:43Z randomized fused 4-colour round (uniform random choice of 1 of 6 balanced colour cuts; shifted unit-grid systematic sampling with component weight `eps` and power weight `eps / 3`; Pass 1 powers then Pass 2 pairs).
     4. `guarded_fused`: 19:43Z deterministic 6-cut guard (no hybrid proposal; tries all 6 balanced colour cuts, picks top-`B` positive-score items for the active threshold objective, chooses the highest-scoring cut).
     5. `guarded_hybrid`: 19:43Z hybrid-first with deterministic two-threshold guard (proposes the hybrid batch first; accepts if it fits budget `d' - d_t <= B` — and for block rounds at most `B` powered bands — and clears the active guard threshold; otherwise falls back to `guarded_fused`). Also test `guarded_allP_hybrid` (adversarial all-`P` hybrid proposal under the same guard) to verify the guard rescues the `Omega(k)` tier failure.
   - **Two-threshold guard exact contract** (`s = d_0 - 1 >= 1`, `p = eps / 3`, `B = ceil(eps * d_t)`, `F = 2 K_X - 1[0 in X] - 1[n-1 in X]`):
     - Low-fringe (`F <= 6s`): accept batch `U` iff `M / N + J(U) / (8s) >= p / 2` (and budget met).
     - High-fringe (`F > 6s`): accept batch `U` iff `J(U) >= p * (F - 4s)` (and budget met).
     - Where `J(U) = sum_{y in U} sum_{z in {y-1, y+1} cap [0, n)} (1[z not in X] - 1[z in X and atom(z) != atom(y)])`.
   - **Representations compared:**
     - `itin`: maximal bands of live rows with consecutive images and equal flattened itinerary (word of original band IDs), matching `observable_recompression_check.py`.
     - `deriv`: finer derivation-token bands (rows carry an opaque token ID; a pair `(A, B)` yields token `('P', A, B)`, a power of band `A` with exponent `q` yields token `('R', A, q)`, with no word-equality coalescing across distinct derivations), directly testing 19:43Z §1 ("keep the finer bands").

3. **Benchmark Families (Container-Safe):**
   - Tiers `tier_double(k)` for `k in {8, 16, 32, 48}` (plus `k = 64` for deterministic/guarded policies if within time budget).
   - Staircase obstruction `obstruction(k)` for `k in {14, 26, 50}`.
   - Five-letter `Omega(sqrt(n))` zero-growth obstruction (19:22Z §4) for `k in {6, 10, 14, 26}`.
   - Minimal-stratum chain `family(m)` for `m in {5, 12, 20, 40}` (`k in {21, 49, 81, 161}`).
   - Two-storey `two_storey(M)` for `M in {16, 64}`.
   - Rotation recurrence `(W, S) -> (3W + 2S, W + S)` for `t in {1..6}`.
   - Rotation by 1 for `n in {8, 16, 32, 64, 128}`.
   - Corpus (`recompression_check.corpus()`): `random binary 800`, `Fibonacci 610`, `Thue-Morse 1024`, `journal text 2500`, `periodic+noise 1500`.

## 2. Invariants Checked on Every State and Round

Every run records exact violation counts (zero tolerance; any non-zero violation is preserved as a concrete counterexample witness with full original coordinates and reproduction JSON):
1. `single_cycle`: initial input permutation is a single cycle.
2. `degeneracy_le_3`: band graph peeling min-degree `<= 3` and proper 4-colouring.
3. `endpoint_ineq`: `2K + ell <= 2 d_t` on every colour cut.
4. `two_pass_exact`: Pass-1-then-Pass-2 induced map and flattened itineraries equal single-pass `induce(U_pow | U_pair)`, and `U_pair` has zero internal chaining after Pass 1.
5. `budget_bound`: `d' - d_t <= k_selected <= ceil(eps * d_t)` for fused rounds and accepted guarded batches.
6. `fringe_identity`: `F == 2 K_X - 1[0 in X] - 1[n-1 in X] == #{j in [1, n) : (j-1 in X) != (j in X)}`.
7. `structural_bounds`: `d_t <= d_0 + F / 2` and `cross <= 2(d_0 - 1)` where `cross = #{j : j-1, j in X and atom(j-1) != atom(j)}`.
8. `fringe_step_bounds`: `F' <= F - J(U)` and `F' <= F + 2s`.
9. `guard_invariants`: on every guarded run, `F_t <= 8s`, `d_t <= 5 d_0`, guard threshold cleared every round, and potential `Phi(X) = ln(N) + F / (8s)` drops by `>= p / 4` (up to `1e-12` floating tolerance, verified with exact `fractions.Fraction` on `J` and `M/N`) on every non-final round.
10. `final_word_exact`: at termination (`len(rows) == 1`), the single surviving row's flattened itinerary equals the exact original orbit word starting from that row.

## 3. Decision Rules and Finite Budget

- **Pass criteria:**
  - All T49 replications match theoretical claims with 0 unexplained discrepancies, OR any discrepancy is isolated and preserved as a reproducible counterexample.
  - Every invariant (1)–(10) has 0 violations across all exhaustive checks and all T46 runs (both `itin` and `deriv`), OR any counterexample breaking a bound (`2K + ell <= 2 d_t`, `d' - d_t <= B`, `F <= 8s`, `d_t <= 5 d_0`, `Delta Phi >= p/4`, or `deriv` preservation) is preserved verbatim with minimal witness.
  - Quantify the exact trade-off `(R, W/d_0, W/(d_0(1+ln(n/d_0))), max d_t/d_0, max F_t/s, P, fallback_rate)` of `guarded_hybrid`, `guarded_fused`, and `fused_rand` against `hybrid` and `allP_hybrid`, and the exact `deriv / itin` overhead ratio.
- **Finite budget:** Container CPU only (Python 3 standard library, deterministic seeds, no workstation jobs, no production `src/` changes, no unsafe code, runtime target < 5 minutes total).
