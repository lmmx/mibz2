# Hybrid ∪ Uniform induction: rounds, work, original-connection fringe, and asymmetric-removal bounds (T39)

- **Investigation:** `grothendieckian-synthesis--hybrid-uniform-union`
- **Mechanism:** `hybrid-uniform-nonchaining-union`
- **Journal task:** `docs/journal/2026-12-08-routing-and-spelling/README.md` **T39** (19:22Z) and `docs/journal/2026-12-08-exchange/1922-claude.md` §3 Question 2 ("Mixing with the hybrid").
- **Frozen protocol base:** `origin/master` `e4430f837a2a74eb1d6205887c847806998c09f5`. Frozen before writing any checker or running any experiment.
- **Distinctness from concurrent work:** Does not duplicate PR `#2916` (T27 phase-first stretch hybrid on tiers), held `grothendieckian-synthesis--hybrid-budget-induction-bounds` (T35–T37 pure/soft-budgeted hybrid and 19:01Z witnesses), or held `grothendieckian-synthesis--certified-hybrid-boundary-scoring` (T42/T44 19:36Z boundary-score fallback and compressed counters).

---

## Frozen protocol

### 1. Question

Two itinerary-band induction policies sit at opposite corners of the 8 December 2026 journal:

- **19:01Z Hybrid (`hybrid_rounds_check.py`)** takes full block rounds when self-atoms exist, else fixes greedy phase roles, completes the bipartition by best-of-16 random completions, and applies the band-neutral stretch rule. It achieves 9–15 rounds on corpus and tiers ($k \le 32$), but lacks a worst-case work certificate (18:46Z staircase obstruction forces $\Omega(\sqrt{n})$ rounds; 19:22Z five-letter family forces $\Omega(\sqrt{n})$ zero-growth rounds; 19:36Z all-P completion forces $\Omega(k)$ rounds on tiers).
- **19:22Z Uniform (`uniform_removal_check.py`)** gives every live row exact removal probability $p = \varepsilon/5$ (prob $4/5$ pair round keeping an $\varepsilon$-subset of maximal $P \to Q$ stretches; prob $1/5$ power round keeping an $\varepsilon$-subset of bands). It proves $\mathbb{E} R = O(\varepsilon^{-1}\log n)$, $\mathbb{E} W = O(\varepsilon^{-1} d_0(1+\ln(n/d_0)))$, $\mathbb{E} P = O(d_0(1+\ln(n/d_0)))$, and $\mathbb{E} d_t \le 5 d_0$ via the original-connection fringe $F_t$ satisfying $\mathbb{E}[F_{t+1} \mid \mathcal{F}_t] \le (1-p)F_t + 4ps$ and $d_t \le d_0 + F_t$. However, it takes 22–34 rounds at $\varepsilon = 1$.

This investigation tests **T39 (Hybrid $\cup$ Uniform)** and **19:22Z Question 2**:

1. **Rounds, work, peak bands, and productions:** When each round unites the hybrid's priced batch $H_t$ and the uniform sample $S_t(\varepsilon)$ while dropping any atom that would chain, does the union simultaneously reach the hybrid's round counts and keep $W / (d_0(1 + \ln(n/d_0)))$, peak $d_t / d_0$, and productions $P$ bounded across synthetic obstructions and corpus inputs?
2. **Conflict-resolution semantics:** Does priority order (hybrid-first vs uniform-first) or legality granularity (exact row-level non-chaining vs strict band-bipartite non-chaining) materially change $R$, $W$, $F_t$, or theoretical guarantees?
3. **Asymmetric-removal certificate conditions (19:22Z Q2):** Do the two proposed sufficient conditions — **(a)** $\Pr(y \in U_t \mid \text{state}) \ge p = \varepsilon/5$ for all live rows $y$, and **(b)** asymmetric deletion probability $\le C p$ at each aligned-middle endpoint (yielding $\mathbb{E}[F_{t+1} \mid \text{state}] \le (1-p)F_t + 2Cps$) — hold for Hybrid $\cup$ Uniform across $\varepsilon \in (0, 1]$, or do explicit single-cycle counterexamples break (a), (b), the fringe drift bound, or multi-round work/fringe scaling?
4. **Adversarial slow-hybrid rescue:** Does uniting with the uniform sample rescue ChatGPT's 19:36Z all-P slow hybrid execution on tiers ($k = 8, 16, 32, 48$)?

### 2. Material drawn on (exact pins at base `e4430f837a2a74eb1d6205887c847806998c09f5`)

- `docs/journal/2026-12-08-routing-and-spelling/hybrid_rounds_check.py`: 19:01Z hybrid policy (`run`).
- `docs/journal/2026-12-08-routing-and-spelling/uniform_removal_check.py`: 19:22Z uniform policy (`run`, `subset`, `stretches`).
- `docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py`: `init`, `bands`, `induce`, `structure`, `choose`, `tier_double`, `two_storey`, `bwt_input`, `perm_input`.
- `docs/journal/2026-12-08-routing-and-spelling/phase_rounds.py`: `phases`.
- `docs/journal/2026-12-08-routing-and-spelling/staircase_obstruction_check.py`: `obstruction(k)`.
- `docs/journal/2026-12-08-routing-and-spelling/minimal_stratum_chain_check.py`: `family(m)`.
- `docs/journal/2026-12-08-routing-and-spelling/boundary_potential_check.py`: `allP_hybrid` and $F_{\text{orig}}(X)$ check.
- `docs/journal/2026-12-08-routing-and-spelling/recompression_check.py`: `corpus()`.
- `docs/journal/2026-12-08-exchange/1922-chatgpt.md`: Work theorem, exact original-connection fringe $F_t$ definition, five-letter $\Omega(\sqrt{n})$ zero-growth family (§4).
- `docs/journal/2026-12-08-exchange/1922-claude.md`: T39 motivation and §3 Question 2.

### 3. Definitions and policy variants (frozen)

All runs operate on maximal itinerary bands (`mode = 'itin'`). Let `rows`, `f`, `obs` be the live state, `lab, d = bands(rows, f, obs)`, `finv = {f[x]: x}`, and `block = {y in rows : lab[finv[y]] == lab[y]}`.

- **Legality (non-chaining):** A selected batch $U = U_{\text{pair}} \cup U_{\text{pow}}$ consists of a set of non-self atoms $A_q$ ($q = (a, b)$, $a \neq b$) and a set of self-bands $B_{\text{pow}} \subseteq \{b : \text{band } b \text{ has a self-atom}\}$ (contributing all self-atom rows $y$ with $\text{lab}(f^{-1}(y)) = \text{lab}(y) = b$).
  - *Row-level non-chaining:* (i) for every $u \in U_{\text{pair}}$, $f(u) \notin U$ and $f^{-1}(u) \notin U$; (ii) no band $b \in B_{\text{pow}}$ is the source or target band of any selected non-self atom $q \in A_{\text{sel}}$. Every non-self atom produces 1 binary rule; every selected self-band $b$ produces $|\{\text{len}(\text{obs}'[x]) : x \in \text{rows}', \text{lab}(x) = b, f(x) \in U_{\text{pow}}\}|$ power rules.
  - *Band-bipartite non-chaining:* additionally requires `sources(pair) ∩ targets(pair) = ∅`.
- **Policy variants:**
  1. `hybrid`: verbatim 19:01Z `hybrid_rounds_check.run` (`tries = 16`).
  2. `uniform(eps)`: verbatim 19:22Z `uniform_removal_check.run`.
  3. `hu-hyb(eps)` (Hybrid-first, row-nonchaining): compute $H_t$ (full `block` if non-empty, else hybrid's best-of-16 stretch atoms) and independently sample $S_t(\varepsilon)$ (prob $4/5$ pair stretches, prob $1/5$ power bands). Accept all of $H_t$, then add each unit (atom or power band) of $S_t$ that preserves row-level non-chaining.
  4. `hu-uni(eps)` (Uniform-first, row-nonchaining): sample $S_t(\varepsilon)$ first, accept all of $S_t$, then add each unit (atom or power band) of $H_t$ that preserves row-level non-chaining.
  5. `hu-band(eps)` / `hu-uni-band(eps)`: same two priorities enforcing strict band-bipartite non-chaining.
  6. `hu-allP-hyb(eps)` / `hu-allP-uni(eps)`: same union with ChatGPT's 19:36Z all-P completion in place of best-of-16 random completion for $H_t$.
- **Exact original-connection fringe $F_t$ (`1922-chatgpt.md` §1):**
  - Partition the $n - 1$ original gaps $(x, x+1)$ ($0 \le x \le n - 2$) into the $s = d_0 - 1$ maximal original gap connections $(x_1, x_1+1), \dots, (x_\ell, x_\ell+1)$ along the initial orbit $f_0$, where a connection starts at a bottom cut (or at a gap whose predecessor pair does not stay adjacent in the same original band) and ends at a top cut (where $x_\ell$ and $x_\ell+1$ lie in different initial itinerary bands).
  - For each connection $c$, maintain its surviving **aligned middle** (a contiguous subsequence of paired surviving vertices $(x_i, x_i+1)$) and its **fringe** (surviving vertices expelled from the middle when one side of an end pair is removed and the other survives). Initially all vertices are in the aligned middle and $F_0 = 0$.
  - On each round removing $U_t$:
    - Any existing fringe vertex removed by $U_t$ leaves the fringe.
    - For each pair $(x, x+1)$ in a connection's aligned middle: if both survive, it stays in the aligned middle; if both are removed, it leaves; if exactly one survives, the surviving endpoint is expelled onto the connection's fringe (incrementing births). (We assert that interior vertices of the aligned middle never split!)
  - $F_t$ is the total number of surviving fringe occurrences across all $s$ connections. We verify on every single transition: (i) interior aligned-middle vertices always share an atom and never split; (ii) $d_t \le d_0 + F_t$; (iii) $d_t \le d_0 + F_{\text{orig}}(X_t) / 2$.
- **Metrics reported:** $R$, $R / \log_2 n$, $W = \sum_t d_t$, $W_{\text{norm}} = W / (d_0 (1 + \ln(n / d_0)))$, $W / (d_0 \log_2 n)$, peak $d_t / d_0$, peak $F_t / s$, mean $F_t / s$, total productions $P$, and dropped-atom fraction.

### 4. Benchmark matrix

- **Tiers** (`tier_double(k)`): $k \in \{8, 16, 32, 48\}$ (5 seeds `0..4`, $\varepsilon \in \{1, 1/2, 1/4\}$; plus $k = 64$ at $\varepsilon = 1$ if runtime fits budget).
- **Staircase obstruction** (`staircase_obstruction_check.obstruction(k)`): $k \in \{14, 26, 50\}$ ($n = 784, 2704, 10000$).
- **Five-letter $\Omega(\sqrt{n})$ zero-growth obstruction** (`1922-chatgpt.md` §4): $k \in \{6, 10, 14, 26\}$ (independently constructed and verified single-cycle, 5 letters, zero initial internal corners).
- **Minimal-stratum chain** (`minimal_stratum_chain_check.family(m)`): $m \in \{5, 10, 20, 40\}$ ($k = 21, 41, 81, 161$).
- **Two-storey family** (`two_storey(M)`): $M \in \{16, 32, 64, 128\}$.
- **Corpus** (`recompression_check.corpus()`): `random binary 800`, `Fibonacci 610`, `Thue-Morse 1024`, `journal text 2500`, `periodic+noise 1500`.
- **Adversarial / analytical witnesses** for Condition (a), Condition (b), fringe drift $\mathbb{E}[F_{t+1} \mid \text{state}] \le (1-p)F_t + 4ps$, and small-$\varepsilon$ scaling ($\varepsilon \in \{1, 1/2, 1/4, 1/8, 1/16\}$).

### 5. Decision rules (frozen; applied once)

1. **DR1 (Rounds & Work at $\varepsilon = 1$):**
   - `MATCHES-HYBRID-ROUNDS` if mean $R_{\text{union}} \le 1.15 \, R_{\text{hybrid}}$ on all non-obstruction benchmarks (tiers $k \le 32$, minimal-stratum chain, two-storey, corpus) while strictly improving or matching on obstructions; otherwise `SLOWER-THAN-HYBRID` with exact ratios.
   - `BOUNDED-WORK-EPS1` if mean $W_{\text{norm}} \le 6.5$ and max $d_t / d_0 \le 5.0$ across every benchmark in §4; otherwise `EXCEEDS-ENVELOPE` naming every violating family.
2. **DR2 (Condition (a): $\min_y \Pr(y \in U_t \mid \text{state}) \ge \varepsilon/5$):**
   - Evaluate analytically and empirically for `hu-hyb` and `hu-uni`. `REFUTED` with a minimal single-cycle counterexample if any live row has $\Pr(y \in U_t \mid \text{state}) < \varepsilon/5$; `PROVED-AND-VERIFIED` if $\Pr(y \in U_t \mid \text{state}) \ge \varepsilon/5$ holds universally.
3. **DR3 (Condition (b) & Fringe Drift $\mathbb{E}[F_{t+1} \mid \text{state}] \le (1-p)F_t + 4ps$):**
   - `CONDITION-B-REFUTED` if an explicit single-cycle family/witness exhibits $\frac{\mathbb{E}[F_{t+1} \mid \text{state}] - (1-p)F_t}{ps} = \Theta(1/\varepsilon)$ (breaking any $\varepsilon$-independent $C$); additionally classify whether multi-round peak $F_t / s$, peak $d_t / d_0$, or $W_{\text{norm}}$ grows with $1/\varepsilon$ or stays bounded by hybrid band-neutrality.
4. **DR4 (19:36Z all-P tier rescue):**
   - `RESCUED` if `hu-allP-hyb(1)` / `hu-allP-uni(1)` collapses the all-P hybrid's $\Theta(k)$ tier rounds to $R / \log_2 n \le 2.5$ with flat $W_{\text{norm}}$ across $k \in \{8, 16, 32, 48\}$; otherwise `UNRESCUED`.

### 6. Form of result & budget

- **Form:** (a)/(b) exact mathematical and empirical settlement of T39 and 19:22Z Q2, with reproducible Python checkers, exact original-connection fringe verification, and minimal constructive counterexamples for any broken bound.
- **Budget:** Two active hours, local CPU, Python 3 standard library only. No `src/`, `bench/`, or workstation queue changes.

---

<!-- RESULTS BELOW THE FROZEN PROTOCOL -->

## Results

Reproduce the full 54,204-transition benchmark matrix with `python3 research/synthesis/hybrid-uniform-union/check.py` (standard library only, ~240 s; writes `results.json`) and reproduce the four exact constructive witnesses in seconds with `python3 research/synthesis/hybrid-uniform-union/verify_witnesses.py` (writes `witnesses.json`).

### Executive summary of frozen verdicts

| Rule | Policy / scope | Frozen verdict | Headline finding |
|---|---|---|---|
| **DR1 (Rounds & Work, $\varepsilon = 1$)** | `hu-hyb(1)` | **MATCHES-HYBRID-ROUNDS & BOUNDED-WORK-EPS1** | Max $R / R_{\text{hybrid}} = 1.033$ (`Thue-Morse 1024`) on non-obstructions; beats `hybrid` on `tiers k=16..64`, `staircase k=14..50`, `five-letter k=6..26`. Across all 21 benchmarks: $W_{\text{norm}} \in [1.25, 2.45]$ (vs `uniform(1)` $4.24\text{--}6.74$), $\max d_t/d_0 \le 1.50$, $\max F_t/s \le 3.00$, 0 budget violations. |
| **DR1 (Rounds & Work, $\varepsilon = 1$)** | `hu-uni(1)` | **SLOWER-THAN-HYBRID & BOUNDED-WORK-EPS1** | Max $R / R_{\text{hybrid}} = 1.620$ (`periodic+noise 1500`: 16.2 vs 10.0), 1.10–1.25× on tiers/corpus. Keeps $W_{\text{norm}} \in [1.90, 4.59] \le 6.5$, $\max d_t/d_0 \le 2.15 \le 5.0$, 0 budget violations at $\varepsilon = 1$. |
| **DR2 (19:22Z Q2 Cond. (a): $\min_y \Pr(y \in U_t) \ge \varepsilon/5$)** | `hu-hyb` / `hu-band` vs `hu-uni` / `hu-uni-band` | **`hu-hyb` / `hu-band`: REFUTED; `hu-uni` / `hu-uni-band`: PROVED-AND-VERIFIED** | **Witness 1** (`n = 4`, `perm = [1, 3, 0, 2]`): exact $\Pr(1 \in U_0) = \Pr(2 \in U_0) = 0$ under `hu-hyb`/`hu-band` (vs `0.2` for `hu-uni`). **Witness 2** (`six_band`, $M = 1023$, $n = 2060$): `hu-band` shields 2,050/2,060 rows (99.51%) to $\Pr = 0$, leaving $\mathbb{E}|U_0| = 10.0 = O(1/n)$; `hu-hyb` shields 1,032/2,060 (50.10%). Live fringe rows are also shielded to $\Pr = 0$ (`two-storey M=16`, step 2, 5/14 fringe rows). |
| **DR3 (19:22Z Q2 Cond. (b), $4ps$ drift, & soft budget $B_t$)** | Both `hu-hyb` & `hu-uni` | **CONDITION-B-REFUTED** | **Witness 3** (`alt-cycle(2m)`): `hu-hyb(1)` breaks $\mathbb{E}[F_1] \le 4ps$ **even at $\varepsilon = 1.0$** (exact $F_1 = s > 0.8s$, $C_{\text{eff}} = 2.50 > 2.0$); as $\varepsilon \to 0$, both `hu-hyb` and `hu-uni` blow up as $C_{\text{eff}} = \Theta(1/\varepsilon)$ (40.0 and 39.1 at $\varepsilon = 1/16$). **Witness 4** (`tiers k=8`, $\varepsilon = 1/16$, $B_t = 2$): atom-by-atom dropping causes **superadditive band growth** ($\Delta d(H) = 0, \Delta d(S) = 1 \implies \Delta d(U) = +3 > B_t = 2$) for both `hu-hyb` (fixed to 0/2000 by stretch-level dropping) and `hu-uni` (20/2000 violations, up to $+4$). Yet multi-round small-$\varepsilon$ runs stay bounded ($W_{\text{norm}} \in [1.47, 3.37]$, $\max d_t/d_0 \le 1.33$). |
| **DR4 (19:36Z all-P slow hybrid rescue on tiers)** | `hu-allP-hyb(1)` & `hu-allP-uni(1)` | **RESCUED** | `allP-hybrid` climbs $R = 11, 18, 27, 41$ ($R/\log_2 n = 1.51 \to 3.35$, $W_{\text{norm}} = 2.43 \to 5.93$) for $k = 8, 16, 32, 48$; `hu-allP-hyb(1)` collapses it to $R = 9.2, 11.6, 13.6, 14.4$ ($R/\log_2 n = 1.26 \to 1.18$, $W_{\text{norm}} = 2.04 \to 1.65$); `hu-allP-uni(1)` to $R = 10.2, 12.8, 15.8, 17.6$ ($R/\log_2 n = 1.40 \to 1.44$, $W_{\text{norm}} = 2.32\text{--}2.37$). |

### 1. Exact invariant verification

Across all **54,204** induced transitions and **14,437,218** interior aligned-middle pairs checked in `check.py`:
- **Interior aligned-middle invariance:** **0 violations** (every interior paired vertex of every original gap connection lies in a single current atom and receives an identical removal decision under every union policy).
- **Exact fringe identity:** $F_t \equiv F_{\text{orig}}(X_t)$ held on **54,204 / 54,204** transitions.
- **Bridge inequalities:** both $d_t \le d_0 + F_t$ and the tighter $d_t \le d_0 + \lfloor F_t / 2 \rfloor$ held on **54,204 / 54,204** transitions.
- **Non-chaining legality & exact single-cycle itinerary reconstruction:** **0 violations** on 54,204 transitions; exact cyclic original itinerary word verified on every run with $n \le 5000$ and exact length $n$ on every run.

### 2. Main benchmark matrix at $\varepsilon = 1.0$ (DR1, means of 5 seeds `0..4`; `tiers k=64` 3 seeds `0..2`)

Here $W_{\text{norm}} = W / (d_0 (1 + \ln(n / d_0)))$, `max d/d0` and `max F/s` are the worst peaks across seeds, and `P` is mean grammar productions. Every policy at $\varepsilon = 1.0$ had **0** per-round budget violations (`d2 - d <= d`).

| Input | $n$ | $d_0$ | `hybrid`: $R$ / $W_{\text{norm}}$ / $\max d/d_0$ / $P$ | `uniform(1)`: $R$ / $W_{\text{norm}}$ / $\max d/d_0$ / $P$ | `hu-hyb(1)`: $R$ / $W_{\text{norm}}$ / $\max d/d_0$ / $\max F/s$ / $P$ | `hu-uni(1)`: $R$ / $W_{\text{norm}}$ / $\max d/d_0$ / $\max F/s$ / $P$ |
|---|---:|---:|---|---|---|---|
| tiers $k=8$ | 158 | 32 | 9.0 / 1.90 / 1.00 / 89.0 | 21.8 / 4.76 / 1.34 / 100.0 | **9.0 / 1.90 / 1.12 / 0.71 / 90.4** | 10.0 / 2.23 / 1.25 / 1.03 / 91.8 |
| tiers $k=16$ | 574 | 64 | 12.0 / 1.89 / 1.00 / 197.0 | 26.8 / 4.69 / 1.27 / 246.4 | **11.2 / 1.86 / 1.17 / 0.78 / 213.8** | 13.4 / 2.30 / 1.28 / 1.14 / 243.6 |
| tiers $k=32$ | 2,174 | 128 | 14.2 / 1.93 / 1.00 / 488.8 | 31.0 / 4.42 / 1.28 / 578.8 | **13.4 / 1.73 / 1.19 / 0.61 / 463.6** | 16.2 / 2.29 / 1.27 / 1.09 / 578.6 |
| tiers $k=48$ | 4,798 | 192 | 16.2 / 1.91 / 1.00 / 760.0 | 35.2 / 4.29 / 1.36 / 1021.0 | **14.4 / 1.59 / 1.18 / 0.66 / 711.4** | 17.8 / 2.29 / 1.28 / 1.18 / 988.8 |
| tiers $k=64$ (3s) | 8,446 | 256 | 17.0 / 1.89 / 1.00 / 1055.3 | 43.0 / 5.13 / 1.33 / 1559.3 | **15.3 / 1.57 / 1.19 / 0.60 / 997.7** | 19.0 / 2.14 / 1.30 / 0.85 / 1227.0 |
| staircase $k=14$ | 784 | 15 | 16.2 / 2.84 / 1.07 / 96.6 | 29.4 / 6.36 / 2.13 / 128.8 | **13.4 / 2.45 / 1.40 / 1.00 / 97.0** | 14.6 / 3.21 / 1.93 / 2.14 / 125.2 |
| staircase $k=26$ | 2,704 | 27 | 27.6 / 4.33 / 1.07 / 265.2 | 34.2 / 6.49 / 1.93 / 274.8 | **15.2 / 2.40 / 1.37 / 0.92 / 197.8** | 18.8 / 3.66 / 1.93 / 2.08 / 287.8 |
| staircase $k=50$ | 10,000 | 51 | 51.6 / 7.53 / 1.04 / 791.2 | 42.0 / 6.74 / 2.14 / 637.8 | **17.2 / 2.32 / 1.25 / 0.84 / 414.2** | 21.2 / 3.73 / 2.00 / 2.08 / 645.0 |
| five-letter $k=6$ | 974 | 13 | 13.0 / 2.08 / 1.08 / 64.0 | 27.2 / 5.74 / 2.15 / 102.6 | **11.6 / 1.95 / 1.38 / 1.00 / 74.8** | 15.6 / 3.49 / 2.15 / 2.67 / 108.0 |
| five-letter $k=10$ | 2,564 | 20 | 18.0 / 2.62 / 1.05 / 135.0 | 32.0 / 5.88 / 1.90 / 192.2 | **12.6 / 1.80 / 1.25 / 0.63 / 114.2** | 17.6 / 3.44 / 2.05 / 2.42 / 182.4 |
| five-letter $k=14$ | 4,906 | 28 | 23.0 / 3.13 / 1.04 / 242.0 | 34.2 / 6.16 / 2.25 / 304.4 | **13.6 / 1.87 / 1.36 / 0.78 / 186.4** | 22.8 / 4.59 / 2.04 / 2.22 / 374.8 |
| five-letter $k=26$ | 16,444 | 52 | 36.0 / 4.64 / 1.02 / 759.0 | 38.4 / 5.96 / 2.12 / 623.6 | **16.4 / 2.02 / 1.37 / 0.78 / 415.2** | 25.0 / 4.38 / 2.08 / 2.24 / 736.8 |
| min-stratum $k=21$ | 43 | 22 | 7.0 / 2.39 / 1.05 / 42.0 | 14.0 / 4.56 / 1.32 / 42.0 | **7.0 / 2.39 / 1.05 / 0.43 / 42.0** | 7.2 / 2.47 / 1.23 / 0.86 / 42.0 |
| min-stratum $k=41$ | 83 | 42 | 8.0 / 2.39 / 1.02 / 82.0 | 17.4 / 5.22 / 1.29 / 82.0 | **8.0 / 2.39 / 1.02 / 0.54 / 82.0** | 9.0 / 2.72 / 1.24 / 0.98 / 82.0 |
| min-stratum $k=81$ | 163 | 82 | 9.0 / 2.39 / 1.01 / 162.0 | 21.0 / 5.03 / 1.27 / 162.0 | **9.0 / 2.39 / 1.01 / 0.48 / 162.0** | 9.8 / 2.59 / 1.26 / 0.95 / 162.0 |
| min-stratum $k=161$ | 323 | 162 | 10.0 / 2.38 / 1.01 / 322.0 | 24.2 / 4.89 / 1.28 / 322.0 | **10.0 / 2.38 / 1.01 / 0.51 / 322.0** | 11.2 / 2.64 / 1.24 / 0.95 / 322.0 |
| two-storey $M=16$ | 32 | 17 | 5.0 / 1.69 / 1.00 / 31.0 | 13.6 / 4.79 / 1.24 / 31.0 | **5.0 / 1.69 / 1.00 / 0.50 / 31.0** | 6.0 / 1.90 / 1.00 / 0.56 / 31.0 |
| two-storey $M=32$ | 64 | 33 | 6.0 / 1.73 / 1.00 / 63.0 | 16.4 / 4.94 / 1.21 / 63.0 | **6.0 / 1.73 / 1.00 / 0.50 / 63.0** | 7.2 / 1.97 / 1.00 / 0.56 / 63.0 |
| two-storey $M=64$ | 128 | 65 | 7.0 / 1.75 / 1.00 / 127.0 | 19.0 / 4.99 / 1.29 / 127.0 | **7.0 / 1.75 / 1.00 / 0.50 / 127.0** | 8.2 / 1.92 / 1.00 / 0.58 / 127.0 |
| two-storey $M=128$ | 256 | 129 | 8.0 / 1.76 / 1.00 / 255.0 | 23.4 / 4.72 / 1.26 / 255.0 | **8.0 / 1.76 / 1.00 / 0.50 / 255.0** | 9.6 / 1.95 / 1.00 / 0.50 / 255.0 |
| random binary 800 | 800 | 420 | 12.0 / 1.98 / 1.00 / 705.4 | 27.0 / 4.29 / 1.00 / 722.8 | **12.0 / 1.98 / 1.00 / 0.42 / 705.0** | 12.8 / 2.23 / 1.00 / 0.65 / 717.4 |
| Fibonacci 610 | 610 | 2 | 13.0 / 2.38 / 1.50 / 19.0 | 27.4 / 5.22 / 2.00 / 17.6 | **13.0 / 2.38 / 1.50 / 3.00 / 19.0** | 14.0 / 2.53 / 2.00 / 6.00 / 17.8 |
| Thue-Morse 1024 | 1,024 | 26 | 12.0 / 1.47 / 1.00 / 119.0 | 30.8 / 5.13 / 1.46 / 164.0 | **12.4 / 1.59 / 1.19 / 0.80 / 121.6** | 14.6 / 2.20 / 1.38 / 1.12 / 145.8 |
| journal text 2500 | 2,500 | 1,549 | 14.0 / 1.91 / 1.00 / 2163.0 | 29.8 / 4.32 / 1.00 / 2224.0 | **14.0 / 1.91 / 1.00 / 0.35 / 2164.0** | 15.0 / 2.15 / 1.00 / 0.57 / 2207.6 |
| periodic+noise 1500 | 1,500 | 17 | 10.0 / 1.25 / 1.06 / 55.0 | 25.4 / 4.24 / 1.88 / 119.6 | **10.0 / 1.25 / 1.06 / 0.81 / 55.0** | 16.2 / 2.85 / 1.65 / 1.88 / 115.8 |

**Band-bipartite variants (`hu-band`, `hu-uni-band`):** On the benchmark suite they match row-nonchaining closely (`tiers k=64`: `hu-band` 15.3 / 1.57, `hu-uni-band` 18.7 / 2.12; `staircase k=50`: 17.2 / 2.37 and 21.2 / 3.68; `five-letter k=26`: 16.2 / 1.99 and 23.6 / 4.04; `journal text 2500`: 14.0 / 1.91 and 15.0 / 2.17), dropping 47–72% of secondary atoms under `hu-band` vs 27–45% under `hu-uni`. However, as Witness 2 shows below, `hu-band` amplifies adversarial mass shielding catastrophically.

### 3. Small-$\varepsilon$ multi-round scaling ($\varepsilon \in \{1, \tfrac{1}{2}, \tfrac{1}{4}, \tfrac{1}{8}, \tfrac{1}{16}\}$, 5 seeds)

| Input | $\varepsilon$ | `uniform`: $R$ / $W_{\text{norm}}$ / $\max d/d_0$ / `bv` | `hu-hyb`: $R$ / $W_{\text{norm}}$ / $\max d/d_0$ / $\max F/s$ / `bv` | `hu-uni`: $R$ / $W_{\text{norm}}$ / $\max d/d_0$ / $\max F/s$ / `bv` |
|---|---:|---|---|---|
| tiers $k=16$ | 0.25 | 122.2 / 18.71 / 1.23 / 0 | 11.8 / 1.89 / 1.06 / 0.62 / 0 | 12.2 / 2.07 / 1.11 / 0.76 / 0 |
| tiers $k=16$ | 0.0625 | 454.8 / 72.44 / 1.25 / 0 | 11.8 / 1.88 / 1.03 / 0.70 / 0 | 12.0 / 1.95 / 1.06 / 0.70 / 0 |
| staircase $k=14$ | 0.25 | 136.6 / 30.09 / 2.20 / 0 | 15.4 / 2.70 / 1.20 / 0.86 / 0 | 17.6 / 3.45 / 1.53 / 1.43 / 0 |
| staircase $k=14$ | 0.0625 | 473.2 / 99.41 / 2.20 / 0 | 15.2 / 2.68 / 1.20 / 1.00 / 0 | 15.8 / 2.92 / 1.33 / 1.00 / **3** |
| staircase $k=26$ | 0.25 | 148.6 / 26.67 / 2.07 / 0 | 17.4 / 2.66 / 1.19 / 0.85 / 0 | 19.0 / 3.22 / 1.48 / 1.08 / 0 |
| staircase $k=26$ | 0.0625 | 624.8 / 124.10 / 2.22 / 0 | 21.0 / 3.21 / 1.11 / 0.85 / 0 | 21.2 / 3.37 / 1.26 / 0.92 / **2** |
| five-letter $k=10$ | 0.25 | 144.2 / 26.55 / 2.10 / 0 | 13.8 / 2.00 / 1.25 / 0.74 / 0 | 18.2 / 3.02 / 1.60 / 1.37 / 0 |
| five-letter $k=10$ | 0.0625 | 471.2 / 91.43 / 2.20 / 0 | 16.4 / 2.35 / 1.20 / 0.74 / 0 | 15.6 / 2.31 / 1.30 / 0.74 / **2** |
| min-stratum $k=41$ | 0.0625 | 326.4 / 76.04 / 1.19 / 0 | 8.0 / 2.39 / 1.02 / 0.54 / 0 | 8.0 / 2.44 / 1.02 / 0.63 / 0 |
| two-storey $M=64$ | 0.0625 | 305.6 / 75.02 / 1.14 / 0 | 7.0 / 1.75 / 1.00 / 0.50 / 0 | 7.6 / 1.78 / 1.00 / 0.50 / 0 |
| Thue-Morse 1024 | 0.0625 | 525.4 / 87.90 / 1.73 / 0 | 12.0 / 1.47 / 1.00 / 0.32 / 0 | 12.8 / 1.71 / 1.12 / 0.80 / 0 |
| journal text 2500 | 0.0625 | 571.2 / 70.79 / 1.00 / 0 | 14.0 / 1.91 / 1.00 / 0.34 / 0 | 13.8 / 1.93 / 1.00 / 0.37 / 0 |

Unlike `uniform`, whose rounds and work scale strictly as $\varepsilon^{-1}$, `hu-hyb` and `hu-uni` stay at $W_{\text{norm}} \in [1.47, 3.37]$ and $\max d_t/d_0 \le 1.33$ down to $\varepsilon = 1/16$ — even on both $\Omega(\sqrt{n})$ obstructions — because a tiny rate of uniform interior cuts breaks the staircase lock while the band-neutral hybrid clears the freed mass. However, `hu-uni` exhibits per-round band-budget violations (`bv > 0`) at $\varepsilon = 1/16$, dissected in Witness 4.

### 4. Rescue of the 19:36Z all-P slow hybrid on tiers (DR4, 5 seeds)

| Input | $n$ | `allP-hybrid`: $R$ ($R/\log_2 n$) / $W_{\text{norm}}$ | `hu-allP-hyb(1)`: $R$ ($R/\log_2 n$) / $W_{\text{norm}}$ / $\max d/d_0$ | `hu-allP-uni(1)`: $R$ ($R/\log_2 n$) / $W_{\text{norm}}$ / $\max d/d_0$ |
|---|---:|---|---|---|
| tiers $k=8$ | 158 | 11 (1.51) / 2.43 | **9.2 (1.26) / 2.04 / 1.19** | 10.2 (1.40) / 2.32 / 1.28 |
| tiers $k=16$ | 574 | 18 (1.96) / 3.33 | **11.6 (1.27) / 1.93 / 1.19** | 12.8 (1.40) / 2.33 / 1.27 |
| tiers $k=32$ | 2,174 | 27 (2.44) / 4.06 | **13.6 (1.23) / 1.76 / 1.20** | 15.8 (1.43) / 2.37 / 1.28 |
| tiers $k=48$ | 4,798 | 41 (3.35) / 5.93 | **14.4 (1.18) / 1.65 / 1.18** | 17.6 (1.44) / 2.33 / 1.28 |

Verdict: **RESCUED**. Even when hybrid's own completion is fixed to the adversarial all-P assignment of 19:36Z, uniting with the uniform sample collapses $\Theta(k)$ rounds back to $1.18\text{--}1.44 \log_2 n$ with flat $W_{\text{norm}}$ and $\max d/d_0 \le 1.28$.

### 5. Four constructive counterexamples to the 19:22Z Q2 certificate route (DR2 & DR3)

All four witnesses are verified independently in `verify_witnesses.py` (`witnesses.json`).

#### Witness 1 — Exact Condition (a) refutation for `hu-hyb` and `hu-band` (`n = 4`)
Take the single-cycle permutation $\pi = [1, 3, 0, 2]$ ($d_0 = 4$, zero self-atoms, orbit $0 \to 1 \to 3 \to 2 \to 0$). Greedy `phases` deterministically selects `{0, 3}`, which is always in $H_0$. Because rows `1` and `2` are orbit-neighbours of `{0, 3}`, every uniform sample containing `1` or `2` chains with $H_0$ and is dropped under hybrid-first priority. Exact enumeration over all $2^4 = 16$ $P/Q$ bipartitions at $\varepsilon = 1.0$ ($p = 0.2$) gives:
- `uniform(1)`: exact $\Pr(y \in U_0) = 0.2$ for all $y \in \{0, 1, 2, 3\}$.
- `hu-hyb(1)` & `hu-band(1)`: exact $\Pr(0) = \Pr(3) = 1.0$, **$\Pr(1) = \Pr(2) = 0.0 < 0.2$**.
- `hu-uni(1)` & `hu-uni-band(1)`: exact $\Pr(0) = \Pr(3) = 0.65$, **$\Pr(1) = \Pr(2) = 0.20 \ge p$** (proved universally since $S_t \subseteq U_t$).

The same shielding hits live **fringe rows**: on `two-storey M=16` at step 2 ($F_2 = 14$, no self-atoms), 5 live fringe rows (`[16, 19, 21, 22, 24]`) have exact $\Pr(y \in U_2) = 0$ under `hu-hyb(1)` (vs $0.1865 \approx 0.2$ under `hu-uni(1)`).

#### Witness 2 — Macroscopic $O(1/n)$ mass shielding on 4-letter 6-band `(1, M, 5, 5, M+2, 1)`
Because atom-level (and band-level) conflict dropping discards an entire wide atom if **one** of its rows chains with a tiny hybrid phase, hybrid-first priority can shield $\Theta(n)$ rows from the uniform sample. On ChatGPT's 4-letter 6-band exchange (`top = [X, A, Z, V, B, Y]` widths `(1, M, 5, 5, M+2, 1)`, `bot = [Z, X, B, A, Y, V]`, single cycle, zero self-atoms), exact enumeration over all $2^6 = 64$ $P/Q$ bipartitions at $\varepsilon = 1.0$ gives:

| $M$ | $n$ | `uniform(1)` exact $\mathbb{E}|U_0|$ (%) / shielded | `hu-uni(1)` exact $\mathbb{E}|U_0|$ (%) / shielded | `hu-hyb(1)` exact $\mathbb{E}|U_0|$ (%) / shielded | `hu-band(1)` exact $\mathbb{E}|U_0|$ (%) / shielded |
|---:|---:|---|---|---|---|
| 15 | 44 | 8.80 (20.00%) / 0 | 12.70 (28.86%) / 0 | 12.00 (27.27%) / 24 | 10.00 (22.73%) / 34 |
| 63 | 140 | 28.00 (20.00%) / 0 | 31.90 (22.79%) / 0 | 21.60 (15.43%) / 72 | 10.00 (7.14%) / 130 |
| 255 | 524 | 104.80 (20.00%) / 0 | 108.70 (20.74%) / 0 | 60.00 (11.45%) / 264 | 10.00 (1.91%) / 514 |
| 1,023 | 2,060 | 412.00 (20.00%) / 0 | 415.90 (20.19%) / 0 | **213.60 (10.37%) / 1,032 (50.1%)** | **10.00 (0.49%) / 2,050 (99.5%)** |

Under `hu-band(1)`, a 10-row end batch locks roles on the large bands $A, B$ and shields all $2M + 4$ remaining rows to exact $\Pr = 0$, driving round-0 mass removal to $10 / (2M + 14) = O(1/n)$ even at $\varepsilon = 1.0$. Even row-level `hu-hyb(1)` shields $M + 9$ rows ($>50\%$) to exact $\Pr = 0$ and cuts expected removal nearly in half. Only `hu-uni(1)` preserves $\ge 20\%$ removal with 0 shielded rows.

#### Witness 3 — Condition (b) and $4ps$-drift refutation on `alt-cycle(2m)` (including at $\varepsilon = 1.0$)
Define for any $m \ge 3$ ($n = 2m$) the single-cycle exchange
$$\pi(2i) = (2i + 3) \bmod n, \qquad \pi(2i + 1) = 2i \bmod n.$$
Every band is a singleton ($d_0 = n$, $s = n - 1$, zero self-atoms), and every original gap $(j, j+1)$ pairs one even and one odd row. Deterministic `hybrid` removes all $m$ even (or all $m$ odd) rows, asymmetrically splitting **every** original gap ($F_1 = s$). Because $H_0$ is unscaled by $\varepsilon$, $C_{\text{eff}} = \mathbb{E}[\text{births}] / (2ps)$ blows up as $\Theta(1/\varepsilon)$ for **both** `hu-hyb` and `hu-uni` (shown for $m = 12, n = 24, s = 23$; uniform bound is $C_{\text{eff}} \le 2.0$, i.e., $\mathbb{E}[F_1] \le 4ps$):

| $\varepsilon$ | $4ps$ | `uniform`: $\mathbb{E}[F_1]$ / $C_{\text{eff}}$ | `hu-hyb`: $\mathbb{E}[F_1]$ / $C_{\text{eff}}$ | `hu-uni`: $\mathbb{E}[F_1]$ / $C_{\text{eff}}$ |
|---:|---:|---|---|---|
| 1.0000 | 18.40 | 8.00 / 0.87 | **23.00 / 2.50 (`> 4ps`)** | 17.28 / 1.88 |
| 0.5000 | 9.20 | 4.47 / 0.97 | **23.00 / 5.00 (`> 4ps`)** | **19.31 / 4.20 (`> 4ps`)** |
| 0.2500 | 4.60 | 2.25 / 0.98 | **23.00 / 10.00 (`> 4ps`)** | **20.80 / 9.04 (`> 4ps`)** |
| 0.0625 | 1.15 | 0.56 / 0.98 | **23.00 / 40.00 (`> 4ps`)** | **22.46 / 39.06 (`> 4ps`)** |

The same $\Theta(1/\varepsilon)$ blowup appears on `tiers k=8` ($s = 31$): `hu-uni` exceeds $4ps$ already at $\varepsilon = 0.25$ ($\mathbb{E}[F_1] = 6.45 > 6.20$, $C_{\text{eff}} = 2.08$) and both reach $C_{\text{eff}} = 4.27$ (`hu-hyb`) and $5.18$ (`hu-uni`) at $\varepsilon = 0.0625$. Thus **no $\varepsilon$-independent constant $C$ exists in Condition (b)** for unscaled Hybrid $\cup$ Uniform.

#### Witness 4 — Superadditive per-round band-budget violation ($d_{t+1} - d_t > B_t = \lceil \varepsilon d_t \rceil$)
Atom-by-atom conflict dropping can shatter a single secondary stretch (which has price $\le +1$ intact) into multiple disconnected detached sub-stretches, or drop a whole-segment credit in $H_t$ while keeping the detached stretch it financed, producing **superadditive band growth** $\Delta d(U) > \Delta d(H) + \Delta d(S)$ and breaking $B_t = \lceil \varepsilon d_t \rceil$:
- **`tiers k=8`, $\varepsilon = 0.0625$, $d = 32$, $B_t = 2$:**
  - `hu-hyb` (trial 778, seeds 53/71): $\Delta d(H) = 0$, $\Delta d(S) = +1$ (one 7-atom uniform stretch), yet dropping 3 chaining atoms splits that stretch into disconnected pieces giving **$\Delta d(U) = +3 > B_t = 2$** (`1 / 2000` draws). **Fix verified:** replacing atom-by-atom dropping of secondary uniform stretches with **stretch-level all-or-nothing dropping** restores $\Delta d(U) = 0$ on that exact draw and gives **`0 / 2000`** budget violations.
  - `hu-uni` (trial 207, seeds 11/29): $\Delta d(H) = 0$, $\Delta d(S) = +1$, yet dropping 11 of 22 hybrid atoms leaves unfinanced interior pieces giving **$\Delta d(U) = +3 > B_t = 2$** (`20 / 2000` draws, max $+4$; and `bv = 3, 2, 2` in 5-seed multi-round runs on `staircase k=14, 26` and `five-letter k=10` at $\varepsilon = 0.0625$).

### 6. What this changes in the programme's picture

1. **Empirical winner (T39):** At $\varepsilon = 1.0$, hybrid-first non-chaining union (`hu-hyb(1)`, preferably with stretch-level dropping on secondary uniform stretches so $B_t$ is never broken) strictly dominates both baselines across the entire suite — matching `hybrid`'s 9–15 rounds and low work ($W_{\text{norm}} \approx 1.25\text{--}2.45$) while collapsing both $\Omega(\sqrt{n})$ obstructions (`staircase k=50`: $51.6 \to 17.2$ rounds; `five-letter k=26`: $36.0 \to 16.4$ rounds) and rescuing the 19:36Z all-P slow tier execution ($41 \to 14.4$ rounds at $k=48$).
2. **Proof-route boundary (19:22Z Q2 closed negatively):** Naive union of an unscaled hybrid batch with the uniform sample **cannot** inherit the 19:22Z uniform work theorem via Conditions (a)+(b): `hu-hyb`/`hu-band` break Condition (a) down to exact $\Pr = 0$ on up to $99.5\%$ of rows (Witnesses 1–2), both `hu-hyb` and `hu-uni` break Condition (b) and the $4ps$ fringe drift with $C_{\text{eff}} = \Theta(1/\varepsilon)$ (Witness 3, already $> 4ps$ at $\varepsilon = 1$ for `hu-hyb`), and atom-by-atom dropping breaks the per-round soft budget $B_t$ via superadditive stretch shattering (Witness 4).
3. **Architectural consequence:** Worst-case certification of a hybrid-speed scheduler must therefore gate the hybrid batch via an explicit progress/boundary potential (such as the 19:36Z T42 score $s(U)$ rather than naive union) — or, if using a union as an uncertified fast heuristic, keep hybrid-first priority with **stretch-level** secondary dropping.
