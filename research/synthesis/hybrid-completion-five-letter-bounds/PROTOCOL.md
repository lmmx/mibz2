# Protocol: Hybrid Completion Distribution, 19:22Z Witnesses & Bought-Band Lifetimes (T45, T40, T32)

- **Investigation:** `grothendieckian-synthesis--hybrid-completion-five-letter-bounds`
- **Mechanism:** `hybrid-random-completion-and-five-letter-obstruction`
- **Base commit:** `e4430f837a2a74eb1d6205887c847806998c09f5`
- **Draws on:**
  - `docs/journal/2026-12-08-routing-and-spelling/hybrid_rounds_check.py@e4430f83`
  - `docs/journal/2026-12-08-routing-and-spelling/boundary_potential_check.py@e4430f83`
  - `docs/journal/2026-12-08-routing-and-spelling/uniform_removal_check.py@e4430f83`
  - `docs/journal/2026-12-08-exchange/1922-chatgpt.md@e4430f83`
  - `docs/journal/2026-12-08-exchange/1936-chatgpt.md@e4430f83`
  - `docs/journal/2026-12-08-exchange/1936-claude.md@e4430f83`

## Scope and non-duplication

This investigation covers three open questions from the 19:01Z–19:36Z journal lineage not held by concurrent investigations (`hybrid-budget-induction-bounds` [T35–T37], `certified-hybrid-boundary-scoring` [T42, T44], `hybrid-uniform-union` [T39], `fused-four-colour-guarded-hybrid` [T46, T49]) or PR #2916:

1. **Part 1 — T45 (Random unlocked-band completion on `tier_double(k)` and completion-strategy phase transition):**
   - On `tier_double(k)` for `k in {8, 16, 32, 48, 64}` (`n = 2(k^2 + 2k - 1)`, `d_0 = 4k`), measure the full seed distribution (mean, median, IQR, p90, p95, max) of `R`, `R / log2(n)`, `W = sum(d_t)`, `W / (d_0 * log2(n))`, `max(d_t / d_0)`, and `prods` under the 19:01Z hybrid policy (`mode = 'itin'`, greedy phase roles locked, then full stretch rule):
     - `tries = 1` (single uniformly random completion of unlocked bands, `p_P = 0.5`),
     - `tries = 4`,
     - `tries = 16` (the 19:01Z reference hybrid).
   - Sample sizes: `64` seeds (`0..63`) for `k in {8, 16, 32}`; `32` seeds (`0..31`) for `k = 48`; `20` seeds (`0..19`) for `k = 64`.
   - **Biased completion phase transition:** on `k in {8, 16, 32, 48}` (16 seeds each), sweep `p_P in {0.0, 0.25, 0.5, 0.75, 0.85, 0.90, 0.95, 0.98, 1.0}` with `tries = 1` (plus deterministic `all-P` = `p_P = 1.0` and `all-Q` = `p_P = 0.0`) to map how the `Omega(k)` all-P propagation barrier breaks down as unlocked `Q` assignments enter the interior.
   - **Deterministic structured completions:** test deterministic unlocked-band completions (`all-P`, `all-Q`, alternating band-ID parity `a % 2 == 0`, alternating top-order parity, alternating band-ID mod 2 inverted) on `k in {8, 16, 32, 48, 64}` to check whether any simple deterministic parity rule achieves `O(log n)` on tiers or still hits an `Omega(k)` slow execution.
   - **Interior-release mechanism telemetry:** record the round-by-round first-detached-interior mass, whole-segment credit count, and live band count on `k = 32` (`tries = 1` median vs worst seed vs `all-P` vs `all-Q`).

2. **Part 2 — T40 (Independent construction & verification of all 19:22Z witnesses, plus hybrid & budgeted-hybrid evaluation):**
   - **2A. Five-letter fixed-alphabet `Omega(sqrt(n))` zero-growth obstruction (`1922-chatgpt.md` §4):**
     - Construct from scratch for `k in {6, 10, 14, 26, 34}` (`k == 2 mod 4`, `Z = 24k - 1`, `w_i = Z - i - 1`, 4 singleton colours below dominant byte `A` + terminal `E^{Z-k}`, Euler-tour switch settings for the two stable binary sorts implementing `omega`).
     - Verify independently: alphabet size `<= 5`, exact single LF cycle of length `n = sum(w_i) + Z - k`, zero initial internal corners, every original gap connection visits the interior of every tier `>= 11` times (and `>= 3` times as required by the proof).
     - Test the 19:01Z hybrid (`eps = 0`) and soft-budgeted hybrid (`B_t = ceil(eps * d_t)`, `eps in {0.05, 0.1, 0.25, 0.5, 1.0}`) plus `uniform(eps = 1.0)` on `k in {6, 10, 14, 26}` (and neutral zero-growth first-half bound on `k = 34` as well): count `R`, first-half rounds `R_half` (to `len(rows) <= n // 2`), `W = sum(d_t)`, `max(d_t / d_0)`, and `prods`, preserving the exact 5-letter column witness!
   - **2B. `S_i / T_i` zero-purchase `ceil(log2(8m))` schedule (`1922-chatgpt.md` §3):**
     - Construct the `8m`-row ring from `1846-chatgpt.md` §3 for odd `m in {5, 7, 9, 13, 17, 25, 33}`.
     - Verify single cycle, exact `2m - 1` right-handed Horn rounds (`horn_zero_payment_check.static_marks`), and explicitly execute ChatGPT's zero-purchase schedule (round 1 remove all `T_i`, round 2 remove slots 2, 3 of all `S_i`, then exact maximum matchings): verify exact round count `R = 2 + ceil(log2(2m)) = ceil(log2(8m))`, `max(d_t) <= d_0` (zero net band purchase on every round), and `W = O(m)`. Compare directly against 19:01Z hybrid (`eps = 0`) and `phases` on the same `S_i / T_i` rings!
   - **2C. Fibonacci-splice `Omega(d_0 log(n / d_0))` tight work lower bound (`1922-chatgpt.md` §1):**
     - Construct single-cycle exchanges splicing `b in {2, 4, 8}` copies of finite Fibonacci words of length `L in {34, 55, 89, 144, 233}` (using distinct per-copy alphabets so each sector is a linear Fibonacci word / reversal with no 4th power).
     - Verify single cycle, no 4th power inside any sector, token-length bound `max_len(round j) <= 3^j` across hybrid and uniform runs, and verify `W / (d_0 * (1 + ln(n / d_0)))` stays bounded below by a positive constant as `L` grows.
   - **2D. 8-row next-corner failure witness (`1922-chatgpt.md` §2):**
     - Independently verify `pi = (1, 2, 3, 6, 7, 0, 4, 5)`: removing detached atom `[3, 4)` takes `d = 4 -> 5`, transported cuts sit at `{2, 6}`, while the induced corners are `{0, 3, 5, 7}` (so neither transported cut is a corner; only the closed seam `3` is).

3. **Part 3 — T32 (Bought-band & fringe-charge birth-to-death lifetimes under soft-budgeted hybrid vs uniform removal):**
   - Implement exact band-birth / band-death and fringe-charge lifetime tracking across rounds on:
     - `tier_double(k)` (`k = 8, 16, 32`),
     - `staircase_obstruction_check.obstruction(k)` (`k = 14, 26`),
     - 5-letter obstruction (`k = 6, 10, 14`),
     - `two_storey(64)`,
     - corpus (`random binary 800`, `Fibonacci 610`, `Thue-Morse 1024`, `journal text 2500`, `periodic+noise 1500`).
   - Compare **soft-budgeted hybrid** (`eps in {0.05, 0.1, 0.25, 0.5}`) against **uniform removal** (`eps in {0.5, 1.0}`), tracking BOTH:
     1. **Exact physical band record lifetimes** (birth round = first round a `(band_itinerary_word)` appears; death round = first round it disappears or changes itinerary — distinguishing *bought* net-increase rounds `d_{t+1} > d_t` from neutral rounds),
     2. **Original-connection fringe-charge lifetimes** (for each original adjacent-row gap `(j-1, j)`, birth round = first round exactly one flank is live; death round = round the remaining flank is deleted; testing ChatGPT's 19:22Z prediction `E[lifetime] <= 5 / eps` under uniform vs empirical lifetimes under budgeted hybrid!).
   - Directly test T32's question: are lifetimes `O(1)` at fixed `eps`, and does `W <= R * d_0 + C * sum(B_t)` hold with small constant `C` (or does budgeted hybrid exhibit long-lived fringe/band charges that inflate `W` relative to `R * d_0 + sum(B_t)`)?

## Frozen verification and decision rules

- **Exactness oracle:** every constructed witness and every transition in a dedicated exhaustive verification sweep (all 116 single-cycle binary columns to length 7 plus all T40 witnesses and T45/T32 sample trajectories) is checked against direct first-return recomputation from `(perm, lab0)`: exact retained cycle, exact ordered itinerary tuples, role disjointness (`P & Q == empty`), non-chaining removal, exact band-price inequality (`d' <= d + #interior - #whole` on pair rounds; `d' - d <= B_t` on budgeted rounds), and exact single-row terminal itinerary of length `n` with `prods >= floor_r2`.
- **T45 scaling decision rule:** classify `tries = 1` random completion on `tier_double(k)` as **consistent with `O(log n)`** if mean `R / log2(n)` and `p95(R) / log2(n)` stay flat or increase by `< 20%` across `k in {16, 32, 48, 64}` while `all-P` grows linearly in `k`; flag heavy-tail or super-logarithmic failure if `p95(R) / log2(n)` or `max(R) / log2(n)` increases monotonically by `> 30%` across `{16, 32, 48, 64}` and preserve the worst-case seed witness.
- **T40 five-letter obstruction decision rule:** confirm the 5-letter fixed-alphabet obstruction against `hybrid(eps = 0)` if `R_half` grows linearly in `k` (`R_half / k >= c > 0` with `max d_t == d_0` during the slow window) across `k = 6, 10, 14, 26, 34`, and measure the threshold `eps` where soft-budgeted hybrid transitions to `O(eps^{-1} log n)` rounds.
- **T32 lifetime decision rule:** report mean, p90, and max exact-record and fringe-charge lifetimes and `(W - R * d_0) / sum(B_t)` (when `sum(B_t) > 0`), plus flag any family where mean fringe-charge lifetime exceeds `5 / eps` (uniform bound) or grows with `n` at fixed `eps`.

## Effort budget

- Pure Python 3 standard library only; no production Rust edits, no unsafe code, no workstation runs.
- Wall-clock compute budget: `<= 15` minutes total across all scripts.
- Deliverables under `research/synthesis/hybrid-completion-five-letter-bounds/`: `PROTOCOL.md`, `LOG.md`, `README.md`, `findings.tsv`, clean reproducible Python scripts, raw CSV/JSON tables, preserved witness artifacts, SHA-256 manifest, and one concise delta in `frontier/deltas/`.
