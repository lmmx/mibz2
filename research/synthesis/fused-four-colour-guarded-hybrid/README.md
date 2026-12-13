# Fused Four-Colour Rounds and the Two-Threshold Deterministic Guard (T46 + T49)

**Investigation:** `grothendieckian-synthesis--fused-four-colour-guarded-hybrid`
**Mechanism:** `four-colour-fused-two-threshold-guard`
**Base:** `e4430f837a2a74eb1d6205887c847806998c09f5` (19:43Z journal entry)
**Protocol:** [PROTOCOL.md](PROTOCOL.md) (frozen at commit `921ccfa4` before running experiments)
**Reproduction:** `python3 -I research/synthesis/fused-four-colour-guarded-hybrid/check.py --check` (standard library only; reproduces [results.json](results.json) byte-for-byte in ~67s)

## Executive Summary

All 19:43Z fused four-colour round and two-threshold deterministic guard theorems (T46 and T49) pass with **0 invariant violations** across:
- **1,315 single-cycle ternary columns** ($n = 2 \dots 8$, **7,890 colour cuts** in both `itin` and `deriv` modes) and **745 single-cycle binary columns** ($n = 2 \dots 12$, **4,470 colour cuts**),
- **6,200 full multi-round adversarial stress runs** across **34,042 induced states** (all 505 ternary columns $n = 2 \dots 7$ plus 120 random 4- and 5-letter columns $n \in [12, 80]$),
- **25 benchmark instances** (tiers $k = 8 \dots 64$, staircase obstructions $k = 14, 26, 50$, 5-letter $\Omega(\sqrt n)$ obstructions $k = 6, 10, 14$, minimal-stratum chains $k = 21 \dots 161$, two-storey $M = 16, 64$, rotation recurrences $t = 3, 5, 6$, and the 5-item corpus) across $\varepsilon \in \{1, \tfrac12, \tfrac14\}$,
- **6 genuinely reachable high-fringe ($F > 6s$) adversarial states** exercising the $F > 6s$ guard branch directly, and
- **3 band representations**: coalesced itineraries (`itin`), derivation-tree nonterminals (`deriv`), and strict zero-coalescing per-old-band-ID kernel records (`band_id`).

**Headline empirical finding:** At $\varepsilon = 1$, the pure deterministic six-cut fused guard (`guarded_fused`, no 16-trial random bipartition search and no greedy phase-role heuristic) **strictly dominates or ties the unmodified 19:01Z reference `hybrid` across all 25 benchmark instances with 0 losses**:
- **Rounds $R$:** 22 wins, 3 ties, **0 losses** (e.g. `journal text 2500`: $14 \to 12$; `random binary 800`: $12 \to 10$; `tiers k=64`: $17 \to 15$; `obstruction k=50`: $52 \to 15$; `five-letter k=14`: $23 \to 12$; `rot-recur t=6`: $13 \to 7$).
- **Cumulative live bands $W = \sum_t d_t$:** 23 wins, 2 ties, **0 losses** (normalized $W / (d_0(1 + \ln(n/d_0))) \in [0.79, 1.96]$ across all 25 instances at $\varepsilon = 1$ — `0.7925` on `rot-recur t=6` to `1.9620` on `obstruction k=26`, vs $4.2$–$6.5$ for the 19:22Z uniform policy and $1.69$–$2.77$ for randomized `fused_rand`).
- **Productions $P$:** 15 wins, 10 ties, **0 losses** (`tiers k=64`: $990 \to 862$; `obstruction k=50`: $779 \to 375$; `journal text 2500`: $2163 \to 2138$).
- **Peak space:** $\max_t d_t / d_0 \le 1.30$ (ceiling $5.0$) and $\max_t F_t / s \le 1.00$ at $\varepsilon = 1$ ($\le 2.00$ across $\varepsilon \in \{1, \tfrac12, \tfrac14\}$, ceiling $8.0$).

Why `guarded_fused` beats `hybrid`: (1) fusing Pass-1 powers with Pass-2 pairs eliminates alternating block/pair rounds (halving rotation recurrences $2t+1 \to t+1$ and saving 2 rounds on text and random binary), and (2) exact 3-degenerate 4-colouring gives every non-self atom cut probability $1/3$ instead of $1/4$, deterministically, with zero Monte Carlo sampling.

When the hybrid proposal is tried first (`guarded_hybrid`), it also has 0 losses against `hybrid` in rounds $R$ and work $W$ (17 wins, 8 ties; productions $P$: 7 wins, 13 ties, 5 losses) and trims 1 round off `guarded_fused` on `tiers k=32..64` ($R = 14$ vs $15$ at $k = 64$, $1.07 \log_2 n$), at higher work ($W/d_0 = 7.43$ vs $6.70$) and productions ($1288$ vs $862$). On the adversarial `allP_hybrid` tier execution, **one single guard fallback** (`fb = 1`) collapses the $\Omega(k)$ failure at every $k = 8 \dots 64$ ($k=64$: $R = 51 \to 15$, $W/d_0 = 30.41 \to 7.73$).

---

## Part A — T49 Exact Replications

### 1. Pure-round optimum `1/4` (`bbca`) vs fused optimum `1/3` (3-cycle)
- `bbca` (`(1, 1, 2, 0)`): single-cycle LF `[1, 2, 3, 0]`, $d = 3$ bands, cyclic band word `[0, 0, 1, 2]` ($A, A, B, C$: one self-join plus directed triangle $A \to B \to C \to A$).
- Exhaustive enumeration over all $2^3 = 8$ bipartitions plus the pure power round confirms every pure round removes **at most 1 of 4 rows** (`bbca_max_rows_per_pure_round = 1`), and all 4 unit indicator vectors are achieved, proving exact pure-round minimax optimum $p = 1/4$.
- On the 3-cycle `bca` (`(1, 2, 0)`, LF `[1, 2, 0]`, $d = 3$, 0 self-atoms), every legal fused/pair round removes **at most 1 of 3 rows** with all 3 unit vectors achieved, proving exact fused optimum $p = 1/3$.

### 2. Rotation-by-1 slow execution under cap alone ($R = n - 1$) vs deterministic guard
| $n$ | cap-only slow $R$ | slow $\max d$ | `guarded_fused` ($\varepsilon=1$) $R$ / $W$ | `guarded_hybrid` ($\varepsilon=1$) $R$ / $W$ |
|---:|---:|---:|---:|---:|
| 8 | 7 | 2 | 2 / 4 | 2 / 4 |
| 16 | 15 | 2 | 2 / 4 | 2 / 4 |
| 32 | 31 | 2 | 2 / 4 | 2 / 4 |
| 64 | 63 | 2 | 2 / 4 | 2 / 4 |
| 128 | 127 | 2 | 2 / 4 | 2 / 4 |

Repeatedly contracting the single `(A, B)` pair preceding the composite ending in `B` stays legal with $d_t = 2 \le 5 d_0$ for $R = n - 1$ rounds. Both guarded policies reject that move and finish in $R = 2, W = 4$ (power compression of `A` plus final pair).

### 3. Exhaustive small columns (`2K + ell <= 2d`, two-pass identity, analytical rate `eps/3`, guard existence)
| suite | columns | colour cuts | max peeling min-deg | $\max (2K+\ell)/(2d)$ | min slack $2d-(2K+\ell)$ | violations |
|---|---:|---:|---:|---:|---:|---:|
| ternary $n = 2 \dots 8$ (`itin`) | 1,315 | 7,890 | 2 | 0.750000 | 1 | **0** |
| ternary $n = 2 \dots 8$ (`deriv`) | 1,315 | 7,890 | 2 | 0.750000 | 1 | **0** |
| binary $n = 2 \dots 12$ (`itin`) | 745 | 4,470 | 2 | 0.750000 | 1 | **0** |

- Across all 7,890 ternary cuts, `K + ell <= d` held on 7,890/7,890 cuts and $\max (K + \ell/3)/d = 0.666667 \le 1$.
- Exact rational (`fractions.Fraction`) marginal verification over all 6 balanced colour cuts and shifted unit-grid systematic sampling confirmed **every row** (self and non-self) has removal probability **identically equal to $\varepsilon/3$** at $\varepsilon \in \{1, 1/2\}$.
- Monte Carlo checks (1,200 draws per cell on 4 states at $\varepsilon \in \{1, 1/2\}$) agree with $\varepsilon/3$ on both self and non-self rows.
- Two-pass execution (Pass 1 powers preserving old band names, Pass 2 eligible `P -> Q` components) matched single-pass `induce(U_pow | U_pair)` with 0 chaining and 0 mismatches, and satisfied $d' - d \le K + \ell$ on all 7,890 + 4,470 cuts.

---

## Part B — T46 Benchmark & Scaling Results ($\varepsilon = 1$, `itin`)

Full $\varepsilon \in \{1, 1/2, 1/4\}$ tables are saved in [t46_suite.tsv](t46_suite.tsv) and [results.json](results.json).

| case | $n$ | $d_0$ | `hybrid` $R$ / $W/d_0$ / $P$ | `guarded_hybrid` ($\varepsilon=1$) $R$ / $W/d_0$ / $\max d/d_0$ / fb / $P$ | `guarded_fused` ($\varepsilon=1$) $R$ / $W/d_0$ / $\max d/d_0$ / $P$ | `fused_rand` (mean 5, $\varepsilon=1$) $R$ / $W_{\text{norm}}$ / $\max d/d_0$ |
|---|---:|---:|---|---|---|---|
| tiers $k=8$ | 158 | 32 | 9 / 5.12 / 93 | 8 / 4.38 / 1.00 / 1 / 93 | **8 / 4.09 / 1.00 / 83** | 10.8 / 2.04 / 1.09 |
| tiers $k=16$ | 574 | 64 | 12 / 5.92 / 195 | 10 / 5.28 / 1.00 / 1 / 230 | **10 / 4.78 / 1.00 / 192** | 13.6 / 1.95 / 1.17 |
| tiers $k=32$ | 2,174 | 128 | 15 / 7.51 / 481 | **12** / 6.27 / 1.00 / 1 / 551 | 13 / **5.90** / 1.00 / **409** | 16.2 / 1.84 / 1.21 |
| tiers $k=48$ | 4,798 | 192 | 16 / 7.93 / 735 | **13** / 6.95 / 1.00 / 1 / 904 | 14 / **6.11** / 1.00 / **650** | 17.4 / 1.76 / 1.22 |
| tiers $k=64$ | 8,446 | 256 | 17 / 8.15 / 990 | **14** / 7.43 / 1.00 / 1 / 1288 | 15 / **6.70** / 1.00 / **862** | — |
| obstruction $k=14$ | 784 | 15 | 16 / 13.87 / 97 | 12 / 10.47 / 1.20 / 1 / 88 | **11 / 9.33 / 1.20 / 78** | 15.4 / 2.77 / 1.60 |
| obstruction $k=26$ | 2,704 | 27 | 28 / 24.63 / 272 | 14 / 11.11 / 1.22 / 2 / 185 | **13 / 11.00 / 1.30 / 164** | 16.8 / 2.50 / 1.52 |
| obstruction $k=50$ | 10,000 | 51 | 52 / 47.67 / 779 | 18 / 14.75 / 1.24 / 1 / 412 | **15 / 11.02 / 1.24 / 375** | 19.2 / 2.67 / 1.59 |
| five-letter $k=6$ | 974 | 12 | 13 / 11.17 / 58 | 10 / 8.83 / 1.25 / 2 / 53 | **9 / 7.17 / 1.17 / 47** | 13.6 / 2.23 / 1.50 |
| five-letter $k=10$ | 2,564 | 20 | 18 / 15.35 / 135 | **11 / 8.90** / 1.15 / 1 / 96 | 12 / 9.60 / 1.15 / **91** | 16.2 / 2.47 / 1.55 |
| five-letter $k=14$ | 4,906 | 28 | 23 / 19.36 / 242 | 13 / 10.75 / 1.18 / 1 / 164 | **12 / 9.64 / 1.14 / 135** | 15.8 / 1.99 / 1.36 |
| min-stratum $k=161$ | 323 | 162 | 10 / 4.02 / 322 | **9 / 3.01 / 1.00** / 1 / 322 | **9 / 3.01 / 1.00 / 322** | 11.8 / 2.39 / 1.00 |
| two-storey $M=64$ | 128 | 65 | 7 / 2.94 / 127 | 7 / 2.94 / 1.00 / 0 / 127 | 7 / 2.94 / 1.00 / 127 | 9.4 / 2.36 / 1.00 |
| rot-recur $t=6$ | 5,042 | 2 | 13 / 16.00 / 25 | 13 / 16.00 / 1.50 / 0 / 25 | **7 / 7.00 / 1.00 / 25** | 16.6 / 2.06 / 1.50 |
| random binary 800 | 800 | 420 | 12 / 3.27 / 705 | 12 / 3.27 / 1.00 / 0 / 705 | **10 / 2.93 / 1.00 / 697** | 14.0 / 2.26 / 1.00 |
| Fibonacci 610 | 610 | 2 | 13 / 16.00 / 19 | **12 / 12.00 / 1.00** / 12 / **13** | **12 / 12.00 / 1.00 / 13** | 13.2 / 2.11 / 1.50 |
| Thue-Morse 1024 | 1,024 | 26 | 12 / 6.88 / 119 | 11 / 6.35 / 1.00 / 1 / 122 | **11 / 5.88 / 1.00 / 117** | 14.2 / 1.69 / 1.04 |
| journal text 2500 | 2,500 | 1,549 | 14 / 2.82 / 2163 | 14 / 2.82 / 1.00 / 0 / 2163 | **12 / 2.57 / 1.00 / 2138** | 16.2 / 2.20 / 1.00 |
| periodic+noise 1500 | 1,500 | 17 | 10 / 6.82 / 55 | 10 / 6.82 / 1.06 / 0 / 55 | **10 / 6.71 / 1.06 / 55** | 14.6 / 1.71 / 1.12 |

### Adversarial `allP_hybrid` rescue on tiers ($k = 8 \dots 64$)
| $k$ | $n$ | `allP_hybrid` $R$ / $W/d_0$ / $P$ | `guarded_allP_hybrid` ($\varepsilon=1$) $R$ / $W/d_0$ / $P$ / fallbacks |
|---:|---:|---|---|
| 8 | 158 | 11 / 6.31 / 99 | 9 / 4.59 / 93 / 1 |
| 16 | 574 | 18 / 10.64 / 307 | 11 / 5.53 / 230 / 1 |
| 32 | 2,174 | 27 / 15.56 / 744 | 13 / 6.59 / 551 / 1 |
| 48 | 4,798 | 41 / 25.01 / 1632 | 14 / 7.22 / 904 / 1 |
| 64 | 8,446 | 51 / 30.41 / 2762 | **15 / 7.73 / 1288 / 1** |

One single guard fallback breaks the protected-interior barrier on both sheets and turns $\Omega(k)$ rounds into $1.15 \log_2 n$.

### Sensitivity to $\varepsilon \in \{1, 1/2, 1/4\}$
- **`fused_rand`** scales cleanly as $\varepsilon^{-1}$ as predicted by theory: normalized work $W_{\text{norm}} \in [1.69, 2.77]$ at $\varepsilon = 1$, $[3.61, 6.39]$ at $\varepsilon = 1/2$, and $[6.82, 13.64]$ at $\varepsilon = 1/4$ (about $2.2\times$ better constants than the 19:22Z pure-round $p = \varepsilon/5$ policy's $4.2$–$6.5$ at $\varepsilon = 1$).
- **`guarded_fused` and `guarded_hybrid`** are nearly invariant to $\varepsilon \in \{1, 1/2, 1/4\}$ on all tested instances (e.g. `journal text 2500`: `guarded_fused` $R = 12, 12, 13$ and $W/d_0 = 2.57, 2.57, 2.58$; `obstruction k=50`: $R = 15, 15, 15$ and $W/d_0 = 11.02, 11.02, 11.14$), because deterministic top-$B$ selection concentrates on the heaviest components and already fits inside $B = \lceil \varepsilon d_t \rceil$ even at $\varepsilon = 1/4$.

---

## Part C — Reachable High-Fringe ($F > 6s$) Branch Stress Test

Because deterministic guarded runs stayed well below $F = 6s$ ($\max F/s \le 3.0$ across the main suite), we explicitly drove 6 benchmark instances into genuinely reachable whole-atom states with $F > 6s$ (by greedily taking legal single-atom moves maximizing $\Delta F$) and verified the high-fringe guard branch $J(U) \ge p(F - 4s)$ at $\varepsilon \in \{1, 1/2, 1/4\}$:

| instance | steps to $F>6s$ | $F$ ($F/s$) | `cross` / $2s$ | $d$ ($\le d_0 + F/2$) | $\varepsilon=1$: $J$ / $F \to F'$ / $d \to d'$ / $\Delta\Phi$ |
|---|---:|---:|---:|---:|---|
| `rot_37_200` | 4 | 7 (7.00s) | 2 / 2 | 5 ($\le 5.5$) | $J=2$, $7 \to 3$, $5 \to 3$, $\Delta\Phi = 1.193$ |
| `rot_recur_t5` | 6 | 8 (8.00s) | 2 / 2 | 5 ($\le 6.0$) | $J=4$, $8 \to 4$, $5 \to 3$, $\Delta\Phi = 0.929$ |
| `Fibonacci_610` | 6 | 8 (8.00s) | 2 / 2 | 5 ($\le 6.0$) | $J=4$, $8 \to 4$, $5 \to 3$, $\Delta\Phi = 1.068$ |
| `obstruction_14` | 43 | 86 (6.14s) | 28 / 28 | 38 ($\le 58.0$) | $J=21$, $86 \to 55$, $38 \to 33$, $\Delta\Phi = 0.715$ |
| `five_letter_6` | 34 | 68 (6.18s) | 22 / 22 | 26 ($\le 46.0$) | $J=31$, $68 \to 33$, $26 \to 23$, $\Delta\Phi = 0.956$ |
| `periodic_1500` | 49 | 98 (6.12s) | 30 / 32 | 24 ($\le 66.0$) | $J=34$, $98 \to 58$, $24 \to 23$, $\Delta\Phi = 0.821$ |

Every check passed at all three $\varepsilon \in \{1, 1/2, 1/4\}$ with 0 violations (`cross <= 2s` hit exact equality on 5/6 states, confirming sharpness).

---

## Part D — Finer Derivation-Token (`deriv`) and Strict Kernel (`band_id`) Representations

1. **`deriv` (grammar nonterminal identity, no word-flattening coalescence):** across all 24 benchmark cases (`guarded_hybrid`, `guarded_fused`, and `hybrid` at $\varepsilon = 1$; [t46_deriv_vs_itin.tsv](t46_deriv_vs_itin.tsv)) and all 6,200 multi-round stress runs, `deriv` had **0 violations** and matched `itin` identically ($W_{\text{deriv}} / W_{\text{itin}} = 1.0000$) on all 24 deterministic cases.
2. **`band_id` (strict 19:43Z §1 linear-kernel representation: fresh unique ID per `(old_band_id, op)`, zero hash-table coalescing across distinct old bands):**
   - On all 48 deterministic guarded runs (24 cases $\times$ `{guarded_hybrid, guarded_fused}` at $\varepsilon = 1$): **0/48 diverged** from `itin` ($W_{\text{band\_id}} / W_{\text{itin}} = 1.0000$, 0 violations).
   - On 75 randomized `fused_rand` corpus runs (5 corpus inputs $\times$ $\varepsilon \in \{1, 1/2, 1/4\}$ $\times$ 5 seeds): **14/75 runs genuinely diverged** from `itin`, with **maximum work overhead `W_band_id / W_itin = 1.0603`** (`random binary 800`, $\varepsilon = 1/2$, seed 0: `W = 3095` vs `2919`, `R = 29` vs `29`, `max d/d0 = 1.00`; first split-rejoin event occurs at Round 2 on original rows `(790, 792)` after intermediate row `791` of original band `414` is split off and then deleted).
   - **Zero invariant violations** (`d_t <= d_0 + F/2`, `cross <= 2s`, `d' - d_t <= B`, `F <= 8s`, `d_t <= 5 d_0`, `final_word_exact`) across all `deriv` and `band_id` runs.

---

## Scope and Caveats

- All results are exact combinatorial / operation-count checks in Python (container CPU only, standard library). No workstation wall-clock timings, no Wikidata 233-block census (Wikidata blocks are absent from this container), and no Rust/production decoder edits are claimed here.
- Physical clock cost of peeling 4-colouring, computing $J(U)$ across 6 cuts, and the two-pass linear chart rebuild (T47) remains to be priced in Rust on the target i9-10900K.
- The `guarded_fused` dominance over `hybrid` holds in rounds, band-scans, and productions on these 25 synthetic + corpus instances; its wall-clock trade-off against unguarded `hybrid` (single-pass pair rounds without 6-cut scoring) depends on the hardware ratio $c_r : c_b : c_p$ (19:43Z Claude Question 3).
- Frozen [PROTOCOL.md](PROTOCOL.md) listed `five-letter k in {6, 10, 14, 26}` and `rot-recur t in {1..6}`; `check.py` ran the 25-case grid with `five-letter k in {6, 10, 14}` and `rot-recur t in {3, 5, 6}` (plus `tiers k=64` in Part E).
