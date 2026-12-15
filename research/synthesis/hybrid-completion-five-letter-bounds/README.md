# Hybrid Completion Distribution, 19:22Z Witnesses & Bought-Band Lifetimes (T45, T40, T32)

- **Investigation:** `grothendieckian-synthesis--hybrid-completion-five-letter-bounds`
- **Mechanism:** `hybrid-random-completion-and-five-letter-obstruction`
- **Base commit:** `e4430f837a2a74eb1d6205887c847806998c09f5`
- **Protocol:** [PROTOCOL.md](PROTOCOL.md) (frozen at `ce69bcc6` before running measurements)

## Executive summary

All three parts execute on exact coalesced itinerary bands (`mode = 'itin'`), verified bit-for-bit against `hybrid_rounds_check.py` and an independent direct first-return oracle across **6,176 / 6,176** transitions on all **314** canonical single-cycle small columns (124 binary `<= 9`, 190 ternary `<= 6`).

1. **T45 — Random completion on `tier_double(k)` (`k = 8..64`) is tightly `O(log n)` with near-zero variance, and `all-P` / `all-Q` are isolated boundary singularities.**
   - Even with a **single** uniformly random coin flip per unlocked band (`tries = 1`, `p_P = 0.5`), `R / log2(n)` is flat at `1.361–1.381` across `k = 8, 16, 32, 48, 64`, `p95(R) / log2(n)` stays `1.369–1.457`, `W / (d_0 log2 n)` decreases monotonically (`0.766 -> 0.715`), and `max(d_t / d_0) = 1.000` everywhere. Spread `max(R) - min(R)` over 64 seeds is only `1–2` rounds.
   - **Both** uniform-side deterministic completions are `Omega(k)`: `all_P` takes `11, 18, 27, 41, 51` rounds (`W / (d_0 log2 n) = 0.86 -> 2.33`) and `all_Q` takes `10, 15, 25, 33, 42` rounds (`W / (d_0 log2 n) = 0.77 -> 1.87`), matching `phases_only` (`12, 20, 27, 37, 43`).
   - **Phase transition (`p_P` sweep at `k = 48`):** even at `p_P = 0.98` (only 2% unlocked bands in `Q`), mean `R` is `19.6` (`max 23`) against `41.0` at `p_P = 1.00`. Round-by-round telemetry at `k = 32` explains why: `all_P` and `all_Q` produce `2–6` whole-segment credits per round in rounds `1..7` yet `det = 0` (`det_mass = 0`), leaving all credits unspent; any mixed `P`/`Q` completion (including deterministic alternating band-ID parity `parity_best`, `R = 9, 12, 16, 17, 18` at `k = 8..64`, `W / (d_0 log2 n) = 0.701` at `k = 64`) immediately spends those credits on `100–296` detached interior rows in rounds `1–3`, shattering the long segments into corners and triggering geometric contraction.

2. **T40 — All four 19:22Z witnesses confirmed independently, and five physical letters defeat `hybrid(eps = 0)` while `eps = 0.05` restores logarithmic scaling.**
   - **Five-letter `Omega(sqrt(n))` zero-growth obstruction (`1922-chatgpt.md` §4):** constructed from scratch via Euler-tour switch settings for `k in {6, 10, 14, 26, 34}` (`n = 974..27,896`). Every instance has alphabet size `5` (`{0,1,2,3=E,4=A}`), a single LF cycle, `0` initial internal corners, and `>= 11` interior visits per connection per tier. Under neutral `hybrid(eps = 0)`, first-half rounds are **exact `R_half = k/2 + 1`** (`4, 6, 8, 14, 18`) with `max_d == d_0` and `0` block rounds; full `R` grows linearly in `k` (`14 -> 44`, `R / log2 n = 1.41 -> 2.98`, `W / (d_0(1 + ln(n/d_0))) = 2.16 -> 5.61`). Adding just a `5–10%` soft band budget (`eps = 0.05..0.10`) collapses `R` to `10.3..17.0` (`R / log2 n = 1.03..1.15` flat), `W / (d_0(1 + ln(n/d_0))) = 1.55..1.86` (3.5–4x lower than `uniform(eps = 1.0)`'s `5.82..7.61`), and `max_d / d_0 <= 1.38`.
   - **`S_i / T_i` ring (`1922-chatgpt.md` §3, `m = 5..33`):** exact right-handed Horn closure takes `2m - 1` (`9..65`) rounds, while ChatGPT's zero-purchase schedule takes exact `ceil(log2(8m))` (`6..9`) rounds with `max_d == d_0` and `W / m = 11.00..11.22`. Notably, unmodified `hybrid(eps = 0)` and `phases_only` also hit exact `ceil(log2(8m))` rounds at zero band purchase because every module seam is an initial common cut.
   - **Fibonacci splice (`1922-chatgpt.md` §1, `b in {2,4,8}`, `L in {34..233}`):** all 15 single-cycle instances are fourth-power-free, satisfy `max_token_len <= 3^j` on every round `j` under both hybrid and uniform, and sustain `W / (d_0(1 + ln(n/d_0))) >= 2.33` (hybrid: `2.33..3.26`) and `>= 4.47` (uniform: `4.47..8.22`).
   - **8-row next-corner failure (`1922-chatgpt.md` §2):** on `pi = (1,2,3,6,7,0,4,5)`, removing detached atom `[3,4)` takes `d: 4 -> 5`, corners become `{0,3,5,7}`, transported cuts `{2,6}` are non-corners, and only the closed seam `3` is a corner.

3. **T32 — Bought-band and fringe lifetimes are `O(1)` under soft-budgeted hybrid, and uniform fringe lifetimes match `5 / eps`.**
   - Across `168` soft-budgeted hybrid runs (`eps in {0.05, 0.10, 0.25, 0.50}`, 14 inputs, 3 seeds), exact new-band-record mean lifetime is `1.00–1.70` rounds and original-gap fringe-charge mean lifetime is `1.79–3.18` rounds (flat in `n` and `eps`).
   - `W <= R * d_0` holds outright on **156 / 168** hybrid runs; the only 12 exceptions are `Fibonacci 610` (`d_0 = 2, W = 32, R = 13, B_used = 0`), where mandatory block remainder splits (`d_t = 3`) add `+6` band-rounds with zero detached purchases. Across all runs with `B_used > 0`, `sum(max(0, d_t - d_0)) / sum(B_used) <= 8.5` (mean `1.0–6.2` on tiers/obstructions, `0.0` on corpus).
   - Under `uniform` (`84` runs), empirical grand-mean fringe-charge lifetime is **5.026** at `eps = 1.0` (theory `5/eps = 5.0`) and **9.624** at `eps = 0.5` (theory `5/eps = 10.0`).

---

## Part 1 — T45: Random completion distribution & phase transition on `tier_double(k)`

### 1A. Random completion seed distributions (`t45_distribution.csv`, `t45_seed_runs.csv`)

| `k` | `n` | `d_0` | `tries` | seeds | `R` mean | `R` med | `R` p95 | `R` max | `R / log2 n` | `p95 / log2 n` | `W / (d_0 log2 n)` | `max d/d_0` | `prods` mean |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | 158 | 32 | 1 | 64 | 9.94 | 10.0 | 10.0 | 10 | 1.361 | 1.369 | 0.766 | 1.000 | 92.8 |
| 8 | 158 | 32 | 16 | 64 | 9.06 | 9.0 | 9.8 | 10 | 1.241 | 1.349 | 0.692 | 1.000 | 90.5 |
| 16 | 574 | 64 | 1 | 64 | 12.66 | 13.0 | 13.0 | 13 | 1.381 | 1.418 | 0.755 | 1.000 | 225.5 |
| 16 | 574 | 64 | 16 | 64 | 12.00 | 12.0 | 12.0 | 12 | 1.309 | 1.309 | 0.677 | 1.000 | 211.2 |
| 32 | 2174 | 128 | 1 | 64 | 15.27 | 15.0 | 16.0 | 16 | 1.377 | 1.443 | 0.734 | 1.000 | 509.9 |
| 32 | 2174 | 128 | 16 | 64 | 14.53 | 15.0 | 15.0 | 15 | 1.311 | 1.353 | 0.669 | 1.000 | 474.7 |
| 48 | 4798 | 192 | 1 | 32 | 16.66 | 17.0 | 17.0 | 17 | 1.362 | 1.390 | 0.723 | 1.000 | 813.1 |
| 48 | 4798 | 192 | 16 | 32 | 15.97 | 16.0 | 17.0 | 17 | 1.306 | 1.390 | 0.661 | 1.000 | 773.5 |
| 64 | 8446 | 256 | 1 | 20 | 17.80 | 18.0 | 19.0 | 19 | 1.365 | 1.457 | 0.715 | 1.000 | 1117.8 |
| 64 | 8446 | 256 | 16 | 20 | 17.05 | 17.0 | 17.1 | 18 | 1.307 | 1.307 | 0.662 | 1.000 | 1080.0 |

**Frozen T45 verdict:** **CONSISTENT WITH `O(log n)`** (and tight concentration). Across `k in {16, 32, 48, 64}`, `R_mean / log2(n)` changes by `-1.2%` (`tries = 1`) and `-0.2%` (`tries = 16`), and `p95 / log2(n)` changes by `+2.7%` (`tries = 1`) and `-0.2%` (`tries = 16`) — well below the `+20%` threshold — while `all_P` grows linearly in `k`.

### 1B. Deterministic completions & biased `p_P` transition (`t45_deterministic.csv`, `t45_bias_sweep.csv`)

| `k` | `all_P` (`R`, `W/(d_0 lg n)`) | `all_Q` (`R`, `W/(d_0 lg n)`) | `phases_only` (`R`) | `parity_even` (`R`) | `parity_best` (`R`, `W/(d_0 lg n)`, `prods`) | `tries=1, p_P=0.98` mean (max) |
|---:|---:|---:|---:|---:|---:|---:|
| 8 | 11 (0.864) | 10 (0.770) | 12 | 10 | 9 (0.749, 97) | 10.8 (11) |
| 16 | 18 (1.161) | 15 (0.919) | 20 | 12 | 12 (0.759, 226) | 15.9 (19) |
| 32 | 27 (1.404) | 25 (1.293) | 27 | 15 | 16 (0.770, 523) | 18.0 (19) |
| 48 | 41 (2.045) | 33 (1.556) | 37 | 17 | 17 (0.742, 776) | 19.6 (23) |
| 64 | 51 (2.331) | 42 (1.873) | 43 | 19 | 18 (0.701, 950) | — |

Round-by-round telemetry (`t45_k32_telemetry.json`) shows `all_P` and `all_Q` generate `2–6` whole-segment credits in every early round (`r1..r7`) with `0` detached interior rows removed, whereas even the worst `tries = 1` seed (seed 50, `R = 16`) immediately spends those credits on `110`, `121`, and `100` detached interior rows in rounds 1–3.

---

## Part 2 — T40: 19:22Z witnesses and the five-letter obstruction

### 2A. Five-letter fixed-alphabet `Omega(sqrt(n))` zero-growth obstruction (`t40_five_letter_structure.csv`, `t40_five_letter_runs.csv`, `t40_five_letter_witnesses.json`)

| `k` | `n` | `d_0` | `|Sigma|` | int. corners | min visits/tier | `R_half` (`eps=0`, `max d`) | `hybrid eps=0`: `R` (`R/lg n`, `W_n`) | `hybrid eps=0.10`: `R` (`R/lg n`, `W_n`, `max d/d_0`) | `uniform eps=1.0`: `R` (`W_n`, `max d/d_0`) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 6 | 974 | 13 | 5 | 0 | 11 | 4 (`13`) | 14.0 (1.41, 2.16) | 10.3 (1.04, 1.55, 1.23) | 28.0 (5.82, 2.31) |
| 10 | 2564 | 21 | 5 | 0 | 11 | 6 (`21`) | 18.0 (1.59, 2.65) | 11.7 (1.03, 1.63, 1.33) | 35.0 (7.61, 2.29) |
| 14 | 4906 | 28 | 5 | 0 | 11 | 8 (`28`) | 23.0 (1.88, 3.15) | 13.0 (1.06, 1.67, 1.25) | 34.0 (5.90, 2.07) |
| 26 | 16444 | 52 | 5 | 0 | 11 | 14 (`52`) | 36.0 (2.57, 4.65) | 15.3 (1.09, 1.81, 1.31) | 38.7 (6.03, 2.02) |
| 34 | 27896 | 69 | 5 | 0 | 11 | 18 (`69`) | 44.0 (2.98, 5.61) | 17.0 (1.15, 1.86, 1.17) | 47.0 (7.43, 1.97) |

Here `W_n = W / (d_0 (1 + ln(n/d_0)))`. Exact witnesses (`z_col`, parameters, and full columns for `k = 6, 10`) are preserved in [t40_five_letter_witnesses.json](t40_five_letter_witnesses.json). **Frozen T40 verdict:** **CONFIRMED** — 5 physical symbols force `R_half = k/2 + 1 = Theta(sqrt(n))` zero-growth rounds under `hybrid(eps = 0)`, and a soft budget `eps >= 0.05` immediately restores `O(log n)` rounds (`R / log2 n = 1.03–1.15`) at `3.5–4x` lower normalized work than `uniform(eps = 1.0)`.

### 2B–2D. `S_i / T_i` ring, Fibonacci splice, and 8-row next-corner witness

- **`S_i / T_i` (`t40_si_ti_comparison.csv`, `m in {5,7,9,13,17,25,33}`):** Horn closure = `2m - 1` (`9..65`), zero-purchase schedule = `ceil(log2(8m))` (`6..9`, `max_d == d_0`, `W / m = 11.00..11.22`), unmodified `hybrid(eps = 0)` and `phases_only` = exact `ceil(log2(8m))` (`6..9`, `max_d == d_0`).
- **Fibonacci splice (`t40_fibonacci_splice.csv`, `b in {2,4,8}`, `L in {34,55,89,144,233}`):** `0 / 15` contain a 4th power; `max_token_len <= 3^j` holds on every round of all 30 runs; `W / (d_0(1 + ln(n/d_0)))` stays in `2.33–3.26` (hybrid) and `4.47–8.22` (uniform).
- **8-row next-corner (`t40_eight_row_witness.json`):** `pi = (1,2,3,6,7,0,4,5)`, detached `[3,4)` (`c = 0`) removed -> `d: 4 -> 5`, corners `{0,3,5,7}`, transported cuts `{2,6}` are non-corners, closed seam `3` is a corner.

---

## Part 3 — T32: Bought-band & fringe-charge lifetimes (`t32_lifetimes.csv`, `t32_lifetimes_runs.csv`)

Selected summary across `eps = 0.10` (hybrid) and `eps = 1.00, 0.50` (uniform), means over 3 seeds:

| Case | `hybrid(0.10)`: new-band life | `hybrid(0.10)`: fringe life | `hybrid(0.10)`: `ex+/B_u` | `uniform(1.0)`: fringe life (bound `5.0`) | `uniform(0.5)`: fringe life (bound `10.0`) |
|---|---:|---:|---:|---:|---:|
| `tiers k=32` | 1.28 | 2.40 | 1.05 | 5.07 | 9.77 |
| `staircase k=26` | 1.46 | 2.15 | 5.36 | 4.68 | 10.07 |
| `five-letter k=14` | 1.51 | 2.01 | 3.72 | 4.99 | 9.13 |
| `two-storey M=64` | 1.00 | 1.90 | 0.00 | 4.83 | 9.71 |
| `journal text 2500` | 1.16 | 2.08 | 0.00 | 4.91 | 9.61 |
| `Fibonacci 610` | 1.56 | 1.92 | 0.00* | 4.58 | 8.43 |

\*On `Fibonacci 610`, `B_used = 0`; the `+6` excess band-rounds (`W = 32` vs `R*d_0 = 26`) come solely from mandatory block remainder splits (`d_t = 3` vs `d_0 = 2`). Across all 156 non-Fibonacci hybrid runs, `W <= R * d_0` holds outright.

---

## Reproduction

Pure Python 3 standard library; run from repository root:

```bash
python3 research/synthesis/hybrid-completion-five-letter-bounds/core.py
python3 research/synthesis/hybrid-completion-five-letter-bounds/exp_t45_tier_completion.py
python3 research/synthesis/hybrid-completion-five-letter-bounds/exp_t40_witnesses.py
python3 research/synthesis/hybrid-completion-five-letter-bounds/exp_t32_lifetimes.py
```

SHA-256 hashes of all scripts and outputs are pinned in [manifest.json](manifest.json).
