# 23 December 2026: Alphabet-DAG literal-chain contraction and equal-word monotonicity

**Claim:** `permutation-product-discovery--alphabet-dag-literal-contraction` · **Scope:** research only (no `src/` change, no i9 queue entry, release untouched) · **Probe:** [`research/permutation-product-probes/alphabet-dag-literal-contraction/`](../../research/permutation-product-probes/alphabet-dag-literal-contraction/) · **Atlas:** [`2026-12-23-alphabet-dag-and-colex-monotonicity.md`](../../frontier/atlas/products/2026-12-23-alphabet-dag-and-colex-monotonicity.md).

## 24 December integration readback

The [matched audit](../../research/permutation-product-probes/alphabet-dag-literal-contraction/AUDIT.md)
resolves a change of predicate, corrects the compacted footprint
and records the Lean check. Preserve the original scorecard below
as a readback of the investigation. Against the actual freeze, P1's
raw successor-order conjecture is false. Only the corrected iterate
law holds. P2 clears the stated numerical thresholds but 42.92%
unbounded with the strict rule falls below the matching alternating
43.34%. P3 is partial because 42.92% at K=7 misses 43%. The stronger
packed K=3 rule permits additional joins after nonliteral commands.
It clears the alternative cut but the same constructor STOP stands.

## Verdict first

Two clean mathematical results and one decisive negative cost result:

1. **Proved & brute-forced (`AlphabetDagElim.lean`, checked at integration, 112,568 small cases + 533 real blocks, 0 violations):**
   `LiteralMonotone`'s strict order theorem holds for **any equal return word `w(k) = w(k')`** (not just length 1), and the general co-lexicographic rule is an **`LF^{d+1}`-iterate law** (with sharp counterexamples showing why `d = 0` fails on raw row index `Ψ_m` and `d ≥ 1` fails on `LF^1`). On all 533 real blocks (`233` Wikidata Open, `150` distinct `c00`, `150` distinct `c07`), **95.4–96.3%** of adjacent same-`F` non-literal pairs share the exact same return word — completely explaining why `psi-closure-decay` saw 49% descents on mixed pairs vs only 1.8–2.3% on non-literal pairs.
2. **Exact static 45% contraction beating `oracleAltElim` across all 3 corpora:**
   Generalizing `bipartite1Elim` (2-level `A/B` cut, 19.7% held-out) to a single static 256-byte alphabet-DAG order `π` (`dagOrderElim`, deleting non-`mark` forward-literal rows with `ρ(L(v)) < ρ(F(v))`, plus non-literal trailing literal absorption) removes **45.18%** of `m` on held-out Wikidata (116), **44.50%** on distinct `c00` (100), and **45.25%** on distinct `c07` (100) — **2.3–2.5×** larger than `bipartite1Elim` and **above** the global non-local `oracleAltElim` ceiling (41.9–43.3%) on every corpus, with **100.0%** of `K = 3` pure-literal chains fitting inside one 64-bit inline edge (`0.730–0.740×` baseline `6B·m`).
3. **STOP on post-wiring realization (constructor-first pinned VM measurements):**
   Every tested post-wiring constructor exceeds or nearly exhausts the `0.872 ns/m` i9-anchored chase+spelling ceiling (even `M2_bip_merge_q`, which reads `q[c]` directly with zero `edges[v]` gather, zero bitset, and zero `π` ordering, pays `1.87–2.06×` its ceiling).

## Why the naive co-lex theorem broke (and how the brute-forcer caught it)

Before running the 533-block census, `verify_theorems.py` tested the naive claim `rev(w_k) < rev(w_{k'}) ⇒ Ψ_m(k) < Ψ_m(k')` and found two minimal counterexamples in under 1 second:

- `d = 0`: `L = (1, 0, 0), S = {0, 1}, k = 0, k' = 1`, `w = (0,)` vs `(0, 1)`. Here `Ψ_m(0) = 1 > 0 = Ψ_m(1)`, while `LF(1) = 0 < 2 = LF(0)` and `L(1) = 0 < 1 = L(0)`. Because `L` is unsorted, `last(w)` orders `L(Ψ_m)` / `LF(Ψ_m)`, not raw row index `Ψ_m`.
- `d = 1`: `L = (1, 0, 0, 0, 0), S = {1, 3}, k = 1, k' = 3`, `w = (0, 0)` vs `(0, 1, 0)`. Here `LF(Ψ_m(1)) = 2 > 0 = LF(Ψ_m(3))`, while `LF²(Ψ_m(1)) = 1 < 4 = LF²(Ψ_m(3))`. Because `LF` compares `(L(y), y)` rather than `(L(y), L(LF(y)))`, offset `d` orders `LF^{d+1}`.

The corrected theorems (`psi_m_strictMono_of_eq_return_word` and `colex_lf_pow_iff`) hold with **0 violations** on 112,568 small cases (139,807 same-`F` pairs) and 533 real blocks (89.3M same-`F` pairs).

## Predictions scorecard (frozen in `PREDICTION.md` before any run)

| Prediction | Outcome |
|---|---|
| P1 (co-lex law, 0 eq-word descents, ≥90% mixed from `d=0`) | **HIT** (after correcting `LF^{d+1}`): 0 eq-word descents, 0 `d=0` `L`-order violations, 95.3–97.0% mixed from `d=0` |
| P2 (self-loops <8%, static `dag_all` ≥40%, `dag_lit` ≥30%, transfer ±6 pp) | **HIT**: self-loops 4.12% (distinct 3.73–3.93%), `dag_all` 42.92% / **45.18% w/ NL** (distinct 44.50–45.25%), `dag_lit` 36.47% |
| P3 (`K=1` 25–35%, `K=3` ≥38%, `K=7` ≥43%) | **HIT**: `K=1` 32.02%, `K=3` 42.42% (45.18% w/ NL), `K=7` 42.92% |
| P4 (constructor-first cost gate) | **STOP**: all post-wiring constructors exceed or barely graze ceiling |
| P5 (closure decay: `desc'` ≥ 4%) | **HIT**: `0.80% → 3.32%` (`K=1`) → `5.04%` (`K=2`) → `5.50%` (`K=3`) → `6.01%` (`+self`) |

## Key measured numbers (pinned VM `taskset -c 1`, Xeon @ 2.00 GHz, 2 MiB L2)

The `check_band_compose` census revealed unexpected clustering inside `D2` literal bands (mean `85.07` rows): eligible pulls form only **936** contiguous runs/block (**45.15 rows/run**), **1,337** `(elig & F-bucket)` runs/block (**31.61 rows/run**), and **4,028** `(elig & target band)` runs/block (**10.49 rows/run**). Even exploiting that via a 2-pointer interval merge (`merge_dag_bench` v2 with exponential advance) did not beat `W4`:

| Arm (Wikidata held-out 116, `m = 13,525,480`) | ms | ns/m | Δ vs W0 | i9-anchored Δ (`W0=0.294`) | vs ceiling |
|---|---:|---:|---:|---:|---:|
| `W0_base_u32` | 15.52 | 1.148 | +0.000 | +0.000 | — |
| `W1_base_u64` | 16.78 | 1.241 | +0.093 | +0.024 | — |
| `W2_order_only_u64` | 18.62 | 1.376 | +0.229 | +0.059 | — |
| `W3b_u64bit_tag_noG` (no gather, no serial sum) | 31.33 | 2.317 | +1.169 | +0.299 | — |
| `W4a_u8_dag_k3` (u8 table, no NL pass) | 56.86 | 4.204 | +3.056 | +0.783 | ~0.90× (excl. NL & chase) |
| `W4_dag_branchy` (u64 bitset + NL pass) | 75.60 | 5.589 | +4.442 | +1.138 | 1.30× (0.872 ceil) |
| `W5_dag_branchless` (unconditional gather) | 103.57 | 7.657 | +6.509 | +1.667 | 1.91× |
| `M2_bip_merge_q` (zero `edges[v]` read, 16.0% cut) | 47.64 | 3.522 | +2.333 | +0.577 | 1.87× (0.309 ceil) |
| `M3_dag_k3_merge` (35.9% cut) | 92.73 | 6.856 | +5.667 | +1.401 | 2.02× (0.692 ceil) |
| `M4_dag_k3_all_nl` (45.2% cut) | 111.63 | 8.254 | +7.065 | +1.747 | 2.00× (0.872 ceil) |
| `W6_dag_brless_compact` (incl. `O(m)` compact) | 151.80 | 11.223 | +10.075 | +2.581 | 2.96× |

On the consumer (`bench_dag`), uncompacted `8B` edges (`910.9 KiB/block`) cut 1-lane `chase1` by `-20.6%` (`-1.245 ns/m`) but left `chase+emit` flat (`-0.033 ns/m`) due to `2×` footprint and the 50/50 `is_nl` branch. Compacted `8B` edges (`499.4 KiB/block`, `0.73×` baseline `6B·m`) cut `chase1` by **`-33.6%` (Wikidata), `-35.0%` (`c00`), `-25.9%` (`c07`)** and `chase+emit` by `-1.175 to -1.510 ns/m`, but compaction cost `+3.56 to +7.84 ns/m` VM (`+0.91 to +2.01 ns/m` i9-anchored).

## Reopen conditions

1. A formulation that deletes `m` **before Pass 1 / induction** (touching `pass1 + wire + chase + spell`, not just `chase + spell`).
2. A SIMD/AVX2 gather kernel over the `45.15`-row/run `LitIv` segments priced under `0.35 ns/m` on i9.
3. A `≤ 4 B` encoding that eliminates both the `911 KiB` uncompacted doubling and the `O(m)` compaction pass.
