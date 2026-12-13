# 19:01Z Hybrid Induction at Scale, Soft Band Budgets, and Witness Replications (T35–T37)

- **Investigation:** `grothendieckian-synthesis--hybrid-budget-induction-bounds`
- **Source pin (`origin/master`):** `f4bde7639689605b70f4120f60f3b487b8913dcc`
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (commit `3e8483d59c4d62197e26b0b7cfb6ad61b70f692d`)
- **Non-duplication of PR #2916:** Open PR #2916 (`2a0b695a2923`, built on 18:25Z `c3f6f0b5`) evaluated an *end-touch-only* phase-first hybrid on `tier_double(k)` (`k = 48, 64`), omitting whole-segment-funded detached interiors, soft band budgets, `obstruction(k)`, `minimal_stratum_chain`, and the 19:01Z witnesses. This investigation evaluates the 19:01Z **full-stretch** hybrid (`hybrid_rounds_check.run`), adds the exact soft band budget `B_t <= ceil(eps * d_t)`, stress-tests Conjecture W adversarially, and independently replays the 19:01Z witnesses (tasks T35–T37).

## Summary of results

1. **T35 — Whole-segment-funded detached interiors eliminate PR #2916's tier degradation under random completion (`checked`):**
   - On `tier_double(k)` for `k = 8, 16, 32, 48, 64, 96` (`n = 158..18,814`), the 19:01Z full-stretch hybrid (`tries = 16`, `eps = 0`) stays flat at **`1.23–1.39 log2 n`** rounds (`R = 16–17` at `k = 48`, `17` across all 5 seeds at `k = 64`, `19` across 3 seeds at `k = 96`), with `W / (d0 log2 n) = 0.60–0.73` and `max d / d0 = 1.000` — cutting PR #2916's end-touch-only hybrid (`30–35` rounds at `k = 48`, `30–32` at `k = 64`) nearly in half and beating both pure `phases` (`43` at `k = 64`, `59` at `k = 96`) and pure `stretch` (`26–28` at `k = 64`).
   - On `minimal_stratum_chain(m)` (`k = 9..161`, `n = 19..323`), zero-budget hybrid stays logarithmic and decreasing in ratio (`R / log2 n: 1.413 -> 1.200`, `W / (d0 log2 n): 0.942 -> 0.482`, exact minimum `prods = n - 1`).
   - On `obstruction(k)` (`k = 14, 26, 50`, `n = 784..10,000`), zero-budget hybrid (`eps = 0`) **fails** the scaling screen as expected from the zero-growth obstruction: first-half rounds double with `k` (`4–5 -> 9 -> 18–19`), full rounds grow `16–19 -> 27–28 -> 52` (`3.91 log2 n`), and `W / (d0(1 + ln(n/d0)))` grows `2.80–3.36 -> 4.22–4.39 -> 7.58–7.60`.

2. **T36 — Soft band budget `eps >= 0.05` immediately collapses every zero-budget obstruction, but adverse completion still breaks Conjecture W even at `eps = 1.00` (`counterexample` + `checked`):**
   - **Conjecture W falsified for worst-case completion even at `eps = 1.00`:** Extending 19:36Z (`eps = 0`, `k <= 32`) to **all soft budgets `eps in [0, 1.0]`** and `k = 8..96`, completing unlocked bands as `all_p` leaves zero unlocked-to-unlocked `P -> Q` detached stretches, so `B_t = d_t` buys **zero** extra stretches. Both `R / log2 n` (`1.506 -> 5.282`, **3.51×**) and `W / (d0(1 + ln(n/d0)))` (`2.43 -> 9.29`, **3.82×**) grow linearly in `k = Theta(sqrt(n))` (`R = 75` at `k = 96`, worse than pure `phases` at `59`), triggering the frozen `> 3×` falsification criterion. On the exact same `tiers k = 96`, the 19:22Z uniform policy stays at `W / (d0(1 + ln)) = 4.11` (`R = 35`), and randomized hybrid (`tries = 16`, `eps = 0.25`) takes `16–17` rounds at `W / (d0(1 + ln)) = 1.42–1.47`.
   - **Single-round universal phase-lock at `eps = 1.00` (0 unlocked bands, immune to `tries = infinity`):** On `(1, M, 5, 5, M+2, 1)` (`d0 = 6`, `M = 9..1001`), greedy phases lock all 6 bands (`Z, V -> P`; `X, A, B, Y -> Q`), so Round 0 removes only `10 / (2M + 14) -> 0` rows even at `eps = 1.00`. Round 1 immediately unblocks (`51` of `106` rows at `M = 51`), and we prove why consecutive-round persistence of a corner lock is geometrically obstructed.
   - **Immediate collapse of zero-growth obstructions at `eps = 0.05` under random completion (`tries = 16`):** On `obstruction(50)`, `eps = 0.05` drops `R` from `52` (`block_free`) / `66–69` (`budgeted_all`) to **`17–19`**, `W / (d0(1 + ln))` from `7.58–10.35` to **`2.28–2.65`**, `max d / d0 <= 1.37`, and `prods` from `779–903` to `398–435`. On the 19:22Z 5-letter obstruction (`k = 10`), `eps = 0.05` drops `R: 36 -> 13` and `W / (d0(1 + ln)): 5.65 -> 1.85`. On the strict-budget deferral witness (`rotation by 2 on 2m+3 rows`), `budgeted_all` at `eps = 0` takes `R = m + 2 = Theta(n)` (`10, 18, 34, 66`), collapsing to `R = 3` at `eps = 0.05`.
   - **Empirical frontier of randomized budgeted hybrid (`tries = 16`, `eps >= 0.05`):** Across all 720 T36 sweep runs, structured stress families (`S_i/T_i`, Fibonacci-splice, spliced extreme mass-ratio obstructions, 4-band Fibonacci reversing IETs up to `n = 64,082`), and 1,800 random multi-scale IET runs (`600` single-cycle IETs × 3 `eps`), `max d_t / d0` never exceeded **`1.75`** and `W / (d0(1 + ln(n/d0)))` never exceeded **`2.82`** (2×–3× below the 19:22Z uniform policy's `4.2–6.5`), with 0 budget violations.
   - **Two proved structural invariants:** (a) No block-to-block cascade under `block_free` (`block_rounds <= R / 2 + 1`); (b) sub-exponential band growth `d_t <= d0 + F_t^{orig}/2 <= d0 (t + 1)` for every legal policy, ruling out `(1 + eps)^t` exponential band compounding.

3. **T37 — All 19:01Z witnesses independently replicated and oracle-verified (`checked`):**
   - `tier_double(32)` seed 9 round 2 (`[1085, 1086)` financing `[302, 436)` of 134 rows starting `(75,9),(75,10),(77,10)`, `0/134` rows in any end-anchored phase, phases remove `69`);
   - Long-lived `A^3` matching family (`N = 8, 16, 32, 64`, exact `t`-round survival with unchanged row/word/arrow under physical-target tie order, exact work `W = 3N + t`);
   - 40-symbol stable-sort routing network verified at both `K = 5` (`D = 32`, `L = 1`, `20` symbols, `128` maximal tie strips) and `K = 7` (`D = 128`, octal-counter+delimiter+`!` clock `ell = 1, L = 2`, `32` symbols, `1,664` maximal tie strips), highlighting that the octal clock condition `2L <= K - 2` first holds at `K = 7` (not `K = 5`, where `L = 1` direct stage clocks suffice for short schedules);
   - Supplemental 19:01Z §1 six-band phase-potential witness and §3 rotation recurrence (`R = 2t + 1`, `max d = 3`, `P_split = t`, `W = 5t + 2`, `prods = 4t + 1` for `t = 1..6`).

---

## Part 1 (T35): 19:01Z full-stretch hybrid at scale

All runs use exact flattened original-label itineraries (`mode = 'itin'`). Parity with `hybrid_rounds_check.py` at `eps = 0`, seed 9 is bit-for-bit exact on all 7 journal inputs (`engine.py`).

### A. Four-letter tiers `tier_double(k)` (`d0 = 4k`, `n = 2(k^2 + 2k - 1)`)

Ranges for `stretch` and `hybrid` cover 5 seeds (`9, 19, 29, 39, 49`; 3 seeds at `k = 96`); `phases` and `hybrid_all_p` are deterministic. All runs have `max d / d0 = 1.000` and `0` fallbacks.

| `k` | `n` | `d0` | policy | `R` | `R / log2 n` | `W / (d0 log2 n)` | `prods` |
|---:|---:|---:|---|---:|---:|---:|---:|
| 8 | 158 | 32 | `phases` | 12 | 1.643 | 0.946 | 111 |
| 8 | 158 | 32 | `hybrid_all_p` | 11 | 1.506 | 0.864 | 99 |
| 8 | 158 | 32 | `stretch` | 12–13 | 1.643–1.780 | 0.958–1.095 | 86–92 |
| 8 | 158 | 32 | **19:01Z `hybrid`** | **9** | **1.232** | **0.667–0.715** | **89–95** |
| 16 | 574 | 64 | `phases` | 20 | 2.182 | 1.274 | 335 |
| 16 | 574 | 64 | `hybrid_all_p` | 18 | 1.964 | 1.161 | 307 |
| 16 | 574 | 64 | `stretch` | 16–17 | 1.746–1.855 | 1.030–1.156 | 198–229 |
| 16 | 574 | 64 | **19:01Z `hybrid`** | **12** | **1.309** | **0.646–0.680** | **195–219** |
| 32 | 2,174 | 128 | `phases` | 27 | 2.436 | 1.442 | 748 |
| 32 | 2,174 | 128 | `hybrid_all_p` | 27 | 2.436 | 1.404 | 744 |
| 32 | 2,174 | 128 | `stretch` | 20–22 | 1.804–1.984 | 1.085–1.169 | 451–512 |
| 32 | 2,174 | 128 | **19:01Z `hybrid`** | **14–15** | **1.263–1.353** | **0.638–0.705** | **436–517** |
| 48 | 4,798 | 192 | `phases` | 37 | 3.026 | 1.851 | 1,763 |
| 48 | 4,798 | 192 | `hybrid_all_p` | 41 | 3.353 | 2.045 | 1,632 |
| 48 | 4,798 | 192 | `stretch` | 23–25 | 1.881–2.045 | 1.156–1.241 | 761–838 |
| 48 | 4,798 | 192 | **19:01Z `hybrid`** | **16–17** | **1.308–1.390** | **0.636–0.727** | **735–882** |
| 64 | 8,446 | 256 | `phases` | 43 | 3.296 | 1.967 | 2,383 |
| 64 | 8,446 | 256 | `hybrid_all_p` | 51 | 3.910 | 2.331 | 2,762 |
| 64 | 8,446 | 256 | `stretch` | 26–28 | 1.993–2.147 | 1.133–1.354 | 1,030–1,138 |
| 64 | 8,446 | 256 | **19:01Z `hybrid`** | **17** | **1.303** | **0.603–0.692** | **926–1,167** |
| 96 | 18,814 | 384 | `phases` | 59 | 4.155 | 2.546 | 5,116 |
| 96 | 18,814 | 384 | `hybrid_all_p` | 75 | 5.282 | 3.200 | 5,676 |
| 96 | 18,814 | 384 | **19:01Z `hybrid`** | **19** | **1.338** | **0.659–0.671** | **1,797** |

Direct contrast with PR #2916: PR #2916's end-touch-only hybrid gave `30–35` rounds at `k = 48` and `30–32` at `k = 64`; including whole-segment-funded detached interiors drops this to `16–17` and `17` rounds with flat `R / log2 n ≈ 1.31` and flat `W / (d0 log2 n) ≈ 0.65` through `k = 96`.

### B. Staircase obstruction `obstruction(k)` (`d0 = k + 1`, `n = 4k^2`, `eps = 0`)

| `k` | `n` | scope | `phases` `R` | `stretch` `R` | `hybrid` `R` | `hybrid` `R / log2 n` | `hybrid` `W / (d0 log2 n)` | `hybrid` `max d / d0` | `hybrid` `prods` |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 14 | 784 | first half | 6 | 5–8 | 4–5 | 0.416–0.520 | 0.416–0.520 | 1.000 | 25–28 |
| 26 | 2,704 | first half | 12 | 13–15 | 9 | 0.789 | 0.789 | 1.000 | 71 |
| 50 | 10,000 | first half | 24 | 43–47 | 18–19 | 1.355–1.430 | 1.355–1.430 | 1.000 | 201–209 |
| 14 | 784 | full | 20 | 24–26 | 16–19 | 1.664–1.976 | 1.442–1.734 | 1.133 | 97–115 |
| 26 | 2,704 | full | 33 | 51–65 | 27–28 | 2.368–2.456 | 2.076–2.160 | 1.074 | 259–272 |
| 50 | 10,000 | full | 58 | 147–203 | 52 | 3.913 | 3.583–3.592 | 1.039 | 779–812 |

Zero-budget hybrid fails the frozen scaling screen on `obstruction(k)` (both `R / log2 n` and `W / (d0 log2 n)` more than double from `k = 14` to `k = 50`), though it still beats pure `stretch` by 3×–4× at `k = 50` because greedy phase roles deterministically capture the end stretches.

### C. Minimal-stratum chain `family(m)` (`k = 4m + 1`, `n = 2k + 1`, `d0 = k + 1`, `eps = 0`)

| `m` | `k` | `n` | `d0` | `stretch` `R` | `hybrid` `R` | `hybrid` `R / log2 n` | `hybrid` `W / (d0 log2 n)` | `max d / d0` | `prods` (`= r2_floor`) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 9 | 19 | 10 | 6–7 | 6 | 1.413 | 0.942 | 1.100 | 18 |
| 5 | 21 | 43 | 22 | 8–10 | 7 | 1.290 | 0.737 | 1.046 | 42 |
| 8 | 33 | 67 | 34 | 10–11 | 8 | 1.319 | 0.669 | 1.029 | 66 |
| 20 | 81 | 163 | 82 | 13–14 | 9 | 1.225 | 0.548 | 1.012 | 162 |
| 30 | 121 | 243 | 122 | 15 | 9 | 1.136 | 0.505 | 1.008 | 242 |
| 40 | 161 | 323 | 162 | 16 | 10 | 1.200 | 0.482 | 1.006 | 322 |

Both `R / log2 n` and `W / (d0 log2 n)` stay bounded and monotonically decline through `k = 161`, matching `phases` and attaining the exact `r2_floor = n - 1` production lower bound.

---

## Part 2 (T36): Soft band budget `B_t <= ceil(eps * d_t)` and Conjecture W

### A. Soft-budget frontier across T35 families and corpus (`t36_budget_sweep.csv`, 720 runs, 0 budget violations)

Selected summary (`budgeted_all`, strict `d_{t+1} - d_t <= B_t` on every round; ranges over seeds `9, 19, 29`):

| input | `n` | `d0` | `eps = 0.00`: `R`, `W/(d0(1+ln))`, `max d/d0` | `eps = 0.05`: `R`, `W/(d0(1+ln))`, `max d/d0` | `eps = 0.25`: `R`, `W/(d0(1+ln))`, `max d/d0` | `eps = 1.00`: `R`, `W/(d0(1+ln))`, `max d/d0` |
|---|---:|---:|---|---|---|---|
| `tiers k=32` | 2,174 | 128 | 14–15, 1.84–2.04, 1.00 | 14, 1.61–1.80, 1.07 | 13, 1.57–1.59, 1.18 | 13, 1.57–1.59, 1.18 |
| `tiers k=64` | 8,446 | 256 | 17, 1.78–2.01, 1.00 | 15–16, 1.51–1.62, 1.11 | 15, 1.49–1.68, 1.21 | 15, 1.49–1.68, 1.21 |
| `obstruction k=14` | 784 | 15 | 18–22, 3.19–3.99, 1.00 | 12–13, 2.14–2.37, 1.27 | 11–12, 1.91–2.25, 1.40 | 11–12, 1.91–2.25, 1.40 |
| `obstruction k=26` | 2,704 | 27 | 26–34, 4.09–5.52, 1.00 | 14–15, 2.15–2.36, 1.26 | 14–15, 2.20–2.44, 1.33 | 14–15, 2.09–2.44, 1.30 |
| `obstruction k=50` | 10,000 | 51 | **66–69, 9.86–10.35, 1.00** | **17–18, 2.28–2.45, 1.24** | **16–17, 2.21–2.33, 1.35** | **16–17, 2.18–2.45, 1.37** |
| `mchain k=161` | 323 | 162 | 10, 2.36–2.38, 1.00 | 10, 2.24–2.29, 1.06 | 9–10, 2.25–2.29, 1.25 | 9–10, 2.25–2.29, 1.25 |
| `two_storey M=64` | 128 | 65 | 7, 1.75, 1.00 | 7, 1.75, 1.00 | 7, 1.75, 1.00 | 7, 1.75, 1.00 |
| `random binary 800` | 800 | 420 | 12, 1.98–1.99, 1.00 | 12, 1.98–1.99, 1.00 | 12, 1.98–1.99, 1.00 | 12, 1.98–1.99, 1.00 |
| `Fibonacci 610` | 610 | 2 | 13, 1.93, 1.00 | 13, 1.93, 1.00 | 13, 1.93, 1.00 | 13, 1.93, 1.00 |
| `Thue-Morse 1024` | 1,024 | 26 | 11, 1.30–1.36, 1.00 | 11, 1.30–1.36, 1.00 | 11, 1.30–1.36, 1.00 | 11, 1.30–1.36, 1.00 |
| `journal text 2500` | 2,500 | 1,549 | 14, 1.91, 1.00 | 14, 1.91, 1.00 | 14, 1.91, 1.00 | 14, 1.91, 1.00 |
| `periodic+noise 1500` | 1,500 | 17 | 17–29, 2.16–3.30, 1.00 | 14, 1.75–1.76, 1.00 | 10, 1.25, 1.06 | 10, 1.25, 1.06 |

Key observations:
- **`obstruction(k)` becomes logarithmic already at `eps = 0.05`:** buying at most 5% bands per round (`<= 3` bands at `k = 50`) collapses rounds by 3×–4× and work by 3×–4.5×, saturating by `eps = 0.25`.
- **`block_free` vs `budgeted_all`:** On `periodic+noise 1500` and on the rotation-by-2 deferral witness (`n = 2m + 3`, `R = m + 2 = 10, 18, 34, 66`), strict deferral (`budgeted_all` at `eps = 0`) degrades; any `eps >= 0.05` eliminates the deferral penalty while still enforcing strict `d_{t+1} - d_t <= B_t`. Conversely, on `Fibonacci 610`, `Thue-Morse 1024`, and `mchain`, `budgeted_all` slightly improves on `block_free` because it lets a higher-mass pair round beat a small block round.

### B. Counterexamples and structural bounds for Conjecture W (`t36_adversarial.json`)

1. **Counterexample 1 — Adverse completion breaks Conjecture W even at `eps = 1.00` (`tier_double(k)`, `all_p`):**
   - For every `eps in [0.0, 1.0]`, `hybrid` with `all_p` completion produces the exact same trajectory:
     `k = 8, 16, 32, 48, 64, 96` → `R = 11, 18, 27, 41, 51, 75` (`R / log2 n = 1.506 -> 5.282`, **3.51×**), `W / (d0 log2 n) = 0.864 -> 3.200` (**3.70×**), `W / (d0(1 + ln)) = 2.43 -> 9.29` (**3.82×**), `prods = 99 -> 5,676`.
   - Mechanism: `all_p` puts every unlocked band into `P`, so zero unlocked-to-unlocked `P -> Q` detached stretches exist for any budget `B_t`. On `tiers k = 96`, uniform removal (`eps = 1.0`) takes `35` rounds at `W / (d0(1 + ln)) = 4.11`, and randomized hybrid (`tries = 16`, `eps = 0.25`) takes `16–17` rounds at `W / (d0(1 + ln)) = 1.42–1.47`.
   - **Verdict:** Conjecture W is **falsified** for arbitrary completions of phase-locked roles, even at `eps = 1.00`.

2. **Counterexample 2 — Single-round universal phase-lock at `eps = 1.00` (`(1, M, 5, 5, M+2, 1)`):**
   - Greedy `phases` locks all 6 bands (`unlocked = 0`), removing only `10 / (2M + 14)` rows on Round 0 (`0.496%` at `M = 1001`) regardless of `eps` or `tries`.
   - **Proved obstruction to consecutive-round persistence of a corner lock:** If a single-source phase starting at corner `c` reaches a wide band `A` (locking `A -> Q`), every row strictly between `c` and `A` lies inside that phase's source image and is removed in that round, forcing `A` directly onto corner `c` on the next round (dually for a single-target phase locking `A -> P`). Thus a corner phase lock cannot hold `A` across consecutive rounds without either a strictly larger conflicting phase removing mass or geometric scale growth (`O(log n)` rounds).

3. **Two proved structural invariants for all legal policies:**
   - **No block-to-block cascade (`block_free`):** Let `U = union_b (I_b cap J_b)` be removed by a full mandatory block round. Any non-self-overlapping band `B` satisfies `I_B cap U = empty` and `f(I_B) cap U = empty` (since `f(x) in I_b cap J_b` implies `x in I_b` by bijectivity of `f`). Thus `B`'s source and image stay untouched and disjoint, and every powered band's surviving `I_b \ J_b` maps to disjoint `J_b \ I_b`. Hence zero self-overlapping bands survive into the next round (`block_rounds <= R / 2 + 1`).
   - **Sub-exponential peak band bound:** Since at most `2(d0 - 1)` originally adjacent live pairs lie in different current atoms (19:36Z), each legal round increases the original-order live/deleted boundary count `F_t^{orig}` by at most `2(d0 - 1)`. Combined with `d_t <= d0 + F_t^{orig}/2`, this gives `d_t <= d0 (t + 1)` for every legal policy, ruling out `(1 + eps)^t` exponential band compounding.

4. **Stress search on randomized (`tries = 16`) budgeted hybrid (`eps >= 0.05`):**
   - Across `five_letter_obstruction` (`k = 6, 10`), `S_i/T_i` (`m = 5..33`), `Fibonacci-splice` (`b = 4..16, L = 89, 233`), extreme mass-ratio spliced obstructions (`n <= 18,000`), 4-band Fibonacci reversing IETs (`n <= 64,082`), and 600 random multi-scale single-cycle IETs (1,800 runs), the worst observed values at `eps >= 0.05` were **`max d_t / d0 = 1.75`**, **`W / (d0(1 + ln)) = 2.82`**, and **`R / log2 n = 1.66`**. No counterexample was found for randomized `tries = 16` completion with `eps >= 0.05`; whether an adversarial family breaks randomized `tries = 16` without the 19:36Z certificate fallback remains open.

---

## Part 3 (T37): Independent replications of 19:01Z witnesses (`t37_witnesses.json`)

1. **Tier `k = 32` round-2 stretch mechanism (`1901-chatgpt.md` §1):**
   - Replayed `tier_double(32)` (`n = 2,174, d0 = 128`, seed `9`). Round 0 removes `13` rows (vs `65` by phases). Round 1 (`2,161` live rows) selects whole segment `[1085, 1086)` (`1` row, atom `(64, 66)`) financing detached stretch `[302, 436)` (`134` rows, beginning with atoms `(75, 9), (75, 10), (77, 10)`). Exactly **`0` of `134`** rows belong to any end-anchored single-source or single-target phase (before role conflicts), while deterministic phases remove `69` rows. Oracle-verified.
2. **Long-lived `A^3` matching family (`1901-chatgpt.md` §4):**
   - Constructed from first principles by inverting a width-5 band translating by `+2` between `v_3` and `v_4` with `(nu_2(j - 1), j)` ordering and `X, v_3, v_4, v_1` last. For `N = 8, 16, 32, 64` (`t = 3, 4, 5, 6`, `n = N + 4`): single cycle verified, mandatory first block produces `A^3` at `X` and `A^2` at `v_3`, and under increasing physical-target tie order `A^3` keeps the exact same original row, itinerary word, and outgoing arrow for all `t` phase rounds (`R = t + 2`), with exact cumulative band work `W = 3N + t` (`27, 52, 101, 198`). Oracle-verified on every transition.
3. **40-symbol stable-sort routing network (`1901-chatgpt.md` §2):**
   - Verified two complete physical BWT relay networks with unequal wire widths and single-cycle preservation:
     - **`K = 5` (`D = 32` wires, `T = 5` stages, `N_base = 80`, `N_total = 400`, `20 <= 40` symbols, `L = 1` distinct stage clocks):** direct physical `lf_of(col)` reproduces every prescribed strip image and intra-wire offset; single cycle preserved; all `128` relay strips are contiguous maximal physical LF runs and exact ties; contracting relay ties recovers `base_perm` identically. Full cube-path switch synthesis also verified on `D = 32`.
     - **`K = 7` (`D = 128` wires, `T = 14` stages, `N_base = 255`, `N_total = 3,570`, `32 <= 40` symbols, exact octal-counter + delimiter + `!` clock `ell = 1, L = 2`):** direct physical LF exact on all `3,570` rows; single cycle preserved; all `1,664` relay strips are maximal physical LF runs and exact ties; tie contraction recovers `base_perm`.
     - **Sharp threshold noted:** At `K = 5`, `K - 2 = 3 < 2L` for any octal-counter+delimiter clock (`L = ell + 1 >= 2`), so `L = 1` distinct stage clocks are used for short `K = 5` schedules; the octal-counter+delimiter clock first satisfies `2L <= K - 2` at `K = 7` (`L = 2`).
4. **Supplemental 19:01Z §1 and §3 checks:**
   - Six-band `(1, M, 5, 5, M+2, 1)` (`M = 9, 15, 51, 201`): phase round removes `10` rows, `d_1 = 6`, `Delta Phi / Phi_0` shrinks `0.1902 -> 0.1170 -> 0.0545 -> 0.0351`.
   - Rotation recurrence `(W, S) -> (3W+2S, W+S)` (`t = 1..6`, `n = 7..5,042`): exact `R = 2t + 1`, `d0 = 2`, `max d = 3`, `P_split = t`, `W = 5t + 2`, `prods = 4t + 1`.

---

## Verification and scope

```sh
python3 -I research/synthesis/hybrid-budget-induction-bounds/engine.py
python3 -I research/synthesis/hybrid-budget-induction-bounds/t35_scaling.py
python3 -I research/synthesis/hybrid-budget-induction-bounds/t36_budget_sweep.py
python3 -I research/synthesis/hybrid-budget-induction-bounds/t36_adversarial.py
python3 -I research/synthesis/hybrid-budget-induction-bounds/t37_witnesses.py
python3 -I research/synthesis/hybrid-budget-induction-bounds/manifest.py --verify
```

Validation: `engine.py` passes bit-for-bit parity with `hybrid_rounds_check.py` (7/7 inputs) and exhaustive original-cycle oracle verification on 80 single-cycle small columns (640 runs, 1,814 transitions across both budget variants and `eps in {0, 0.25, 0.5, 1.0}`), plus oracle checks on T35/T36/T37 trajectories and 0 budget violations across all 2,653 budgeted runs. Pure Python 3 standard library; no production code, unsafe code, target-machine timings, or Wikidata claims.

### What this changes in `grothendieckian-synthesis`

1. Resolves journal tasks T35–T37 and separates three induction regimes cleanly: zero-growth (`eps = 0`, defeated by `obstruction(k)` and 5-letter exchanges), adverse-completion budgeted hybrid (still defeated on `tier_double(k)` even at `eps = 1.00`), and randomized soft-budgeted hybrid (`eps >= 0.05`, `tries = 16`, staying at `W/(d0(1+ln)) <= 2.82`, `max d/d0 <= 1.75`, 2×–3× below the certified uniform policy's constants across every tested family).
2. Explains the gap with PR #2916: adding whole-segment-funded detached interiors is what keeps the 19:01Z hybrid flat at `~1.31 log2 n` rounds on `tier_double(k)` through `k = 96`.
3. For a practical `O(d_t)` round builder (T41/T42–T45), a soft budget of `eps = 0.05..0.10` already captures nearly the entire round/work benefit on obstructions while keeping peak bands within `1.4 d0`, and pairing it with the 19:36Z certificate fallback protects against adverse completions without sacrificing its low constants on text-like inputs.
