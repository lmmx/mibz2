# Registration: Near-Monge contiguous partition structure of permutation and BWT objectives

Frozen on 2 December 2026 on `origin/master` `ef6832234e163dde64fea4c32a37f9b6708552b9` before any implementation, corpus build, or measurement. Claim: `permutation-product-discovery`.

## Primary sources and unanswered mathematical question

Three prior artifacts motivate this investigation:

1. `docs/journal/2026-11-30-permutation-arxiv-leads/README.md` §1 highlights Yanqiao Chen's *Min-Plus Products and Dynamic Programming with Few Violations of the Adjacent Monge Inequalities* (`arXiv:2611.34733v1`, 25 November 2026), which proves that when a contiguous block-cost matrix $B[i, j]$ can be written as a constant-time convex Monge oracle minus $r$ positive internal-interval rectangle rewards (equivalently having $s(B)$ negative adjacent mixed differences), optimal contiguous partitioning can be solved exactly in $O((N + r) \log^3 N)$ time and $O(N + r)$ working space instead of $O(N^2)$. The lead explicitly asks: *"The first experiment would be to measure whether an appropriate permutation partition cost actually satisfies the paper's structural assumptions."*
2. `frontier/atlas/products/2026-12-01-kgram-flat-frontier.md` (#2109) completed the single-interval $k$-gram return-map map across $k \in \{1..4\}$ and four corpora (`wikidata`, `docs_md`, `src_rs`, `repo_json`), proving `0/12` pass on dense non-Open (`r/n >= 0.21`) corpora and naming near-Monge contiguous partition structure as a distinct next direction.
3. `frontier/atlas/products/2026-12-01-pla-band-navigation.md` (#2135) established exact affine-band decomposition (`B(p) = B(p^{-1})`), optimal $\varepsilon$-PLA structural compression (`153x–323x`), the recursive-PLA random-access obstruction against $O(1)$ shift directories (`uniform_dir`), and the exact `move_d2_fl` vs `4n` dense crossover, again naming near-Monge contiguous partition violation counts as the remaining untested arXiv lead.

**Core mathematical question:** Which concrete permutation and BWT contiguous partitioning objectives actually satisfy exact Monge ($s(B) = 0$) or Chen's sparse near-Monge condition ($s(B) = O(N)$ or $O(N \log N)$), and which violate it densely ($s(B) = \Theta(N^2)$)? Furthermore, for the one natural permutation-graph objective where an exact $O(B)$ rectangle certificate holds unconditionally for every finite bijection — **ordered band-overlap locality / modularity slab partitioning** — does an exact $O((B + r) \log^3 B)$ kinetic Monge tournament-tree solver match brute-force $O(B^2)$ DP bit-for-bit, scale to full 900 KiB real BWT blocks ($B \approx 65\text{k}..330\text{k}$), and discover contiguous slabs with higher in-slab $FL$ transition locality than equal-row or equal-band slabs?

## Definitions and sign convention

Let a finite bijection $p : [0, n) \to [0, n)$ be decomposed into its $B \ge 1$ maximal contiguous affine bands $I_t = [s_t, s_{t+1})$ ($0 = s_0 < s_1 < \dots < s_B = n$, width $w_t = s_{t+1} - s_t \ge 1$, destination start $d_t = p(s_t)$ so $p(x) = d_t + (x - s_t)$ on $I_t$). For a window of $N$ consecutive bands ($0 \le i \le j \le N$) and block cost $B[i, j]$ on $[i, j)$ with $B[i, i] = 0$, the **adjacent mixed difference** at $(i, j)$ ($0 \le i < j < N$) is:

$$D_B(i, j) := B[i, j+1] + B[i+1, j] - B[i, j] - B[i+1, j+1].$$

- $B$ is **convex Monge** iff $D_B(i, j) \ge 0$ everywhere; a **Monge violation** is a strictly negative cell $D_B(i, j) < 0$ (for floating-point objectives, we report both exact/zero-tolerance `< -1e-12 * max(1, |B|)` and raw `< 0` counts; all integer objectives use exact `i128` arithmetic with zero tolerance ambiguity).
- $B$ is **anti-Monge** iff $D_B(i, j) \le 0$ everywhere.
- We report both **interior** violation counts ($0 \le i,\; i + 1 < j < N$, total $M_{\text{int}} = \binom{N-1}{2}$ cells) and **all-cell** violation counts ($0 \le i < j < N$, including the superadditivity diagonal $j = i + 1$, total $M_{\text{all}} = \binom{N}{2}$ cells).

## Four mathematical theorems to prove and verify exhaustively

1. **Theorem 1 (Exact strict Monge for linear-scan directory, squared-span, and constant-$L_2$ objectives):**
   - For $B_{\text{lin}}(i, j) = (s_j - s_i)(j - i)$: $D_{\text{lin}}(i, j) = (s_{i+1} - s_i) + (s_{j+1} - s_j) \ge 2 > 0$ for all $0 \le i < j < N$, so $s_{\text{all}}(B_{\text{lin}}) = 0$.
   - For $B_{\text{sq}}(i, j) = (s_j - s_i)^2$: $D_{\text{sq}}(i, j) = 2(s_{i+1} - s_i)(s_{j+1} - s_j) \ge 2 > 0$, so $s_{\text{all}}(B_{\text{sq}}) = 0$.
   - For $L_2$ constant-mean variance $B_{\text{var}}(i, j) = \sum_{t=i}^{j-1} (y_t - \bar{y}_{i,j})^2$ on any non-decreasing sequence $y_0 \le \dots \le y_{N-1}$: $D_{\text{var}}(i, j) \ge 0$, so $s_{\text{all}}(B_{\text{var}}) = 0$ (control).
2. **Theorem 2 (Exact violation criterion for concave-weighted directory costs and $\Theta(N \log N)$ universality for `bsearch_ceil`):**
   For $B_h(i, j) = (s_j - s_i)\,h(j - i)$ with $h(0) = 0$, $a = s_{i+1} - s_i$, $b = s_{j+1} - s_j$, $S_{\text{mid}} = s_j - s_{i+1}$, $m = j - i \ge 1$:
   $$D_h(i, j) = (a + b)\,\Delta_1 h(m) + S_{\text{mid}}\,\Delta_2 h(m),$$
   where $\Delta_1 h(m) = h(m+1) - h(m)$ and $\Delta_2 h(m) = h(m+1) - 2h(m) + h(m-1)$.
   - **Corollary 2a (`bsearch_log`, $h(m) = \log_2(m + 1)$):** $D_{\log}(i, j) < 0$ iff $m \ge 2$ and $S_{\text{mid}} / (a + b) > \ln((m+2)/(m+1)) / \ln(1 + 1/(m(m+2))) \in (m, m + 3/2)$. On uniform-width bands, $s_{\text{all}}(B_{\log}) = 0$ identically. The exact minimal integer-width violation occurs at $B = 3, n = 7$ with widths $(1, 5, 1)$ (while $(1, 4, 1)$ has $D > 0$).
   - **Corollary 2b (`bsearch_ceil`, $h(m) = \lceil \log_2(m + 1) \rceil$):** $D_{\text{ceil}}(i, j) < 0$ iff $m = j - i$ is a power of two $2^k$ ($k \ge 1$), in which case $D_{\text{ceil}}(i, i + 2^k) = -S_{\text{mid}} < 0$ unconditionally. Hence for **every** strictly increasing boundary array of length $N$:
     $$s_{\text{all}}(B_{\text{ceil}}) = s_{\text{int}}(B_{\text{ceil}}) = \sum_{k=1}^{\lfloor \log_2(N - 1) \rfloor} (N - 1 - 2^k) = \Theta(N \log N).$$
3. **Theorem 3 (Exact anti-Monge for distinct-target count and image-diameter):**
   For any target-label map $c_t$ and scalar sequence $v_t$:
   - $B_{\text{dist}}(i, j) = |\{c_t : i \le t < j\}|$ satisfies $D_{\text{dist}}(i, j) \in \{-1, 0\}$ everywhere ($0$ positive mixed differences).
   - $B_{\text{diam}}(i, j) = \max_{t \in [i, j)} v_t - \min_{t \in [i, j)} v_t$ satisfies $D_{\text{diam}}(i, j) \le 0$ everywhere.
4. **Theorem 4 (Exact $O(B)$ band-overlap graph and near-Monge certificate for every finite bijection):**
   For every finite bijection $p : [0, n) \to [0, n)$ with $B \ge 1$ maximal affine bands, define the directed band-overlap graph $G_{\text{band}}(p)$ with edge $(a, b)$ of weight $w_{\text{ov}}(a, b) = |p(I_a) \cap I_b|$ whenever $p(I_a) \cap I_b \ne \emptyset$. Then:
   $$B \le |E_{\text{band}}| = 2B - 1 - c_{\text{coinc}} \le 2B - 1, \qquad \sum_{(a, b) \in E_{\text{band}}} w_{\text{ov}}(a, b) = n,$$
   where $c_{\text{coinc}} = |\{d_a : d_a > 0\} \cap \{s_b : 1 \le b < B\}|$ is the interior cut-coincidence count.
   Consequently, for ANY convex Monge block penalty $C(u, v)$ and internal-transition reward weight $\lambda > 0$, the ordered band-locality / modularity block cost
   $$B_{\text{loc}}(u, v) := C(u, v) - \lambda \sum_{\substack{u \le a < v,\; u \le b < v \\ (a, b) \in E_{\text{band}}}} w_{\text{ov}}(a, b)$$
   decomposes exactly (up to partition-invariant self-loop additive terms) into $C(u, v)$ minus at most $r \le |E_{\text{off}}| \le 2B - 1$ positive internal-pair rectangles $R_{a', b'}(u, v) = \mathbf{1}[u \le a' \text{ and } b' < v]$ ($a' < b'$), guaranteeing:
   $$s_{\text{all}}(B_{\text{loc}}) \le r \le 2B - 1 = O(B)$$
   for every finite bijection $p$ and every $\lambda > 0$, placing exact contiguous slab partitioning unconditionally in Chen's $O((B + r) \log^3 B) = O(B \log^3 B)$ regime.

## Frozen empirical questions and strict C2 decision rules

### Q1 — Adjacent Monge violation scaling dichotomy across real BWT and synthetic permutation objectives

Measure exact $s_{\text{int}}(N)$, $s_{\text{all}}(N)$, violation density $s_{\text{int}}(N) / \binom{N-1}{2}$, and empirical log-log scaling exponent $\alpha$ (fitted over $N \in \{64, 128, 256, 512\}$; plus $N = 1024$ where $O(N^2)$ matrix evaluation completes within budget) on **eight concrete contiguous partition objectives**:

1. `lin_dir`: $(s_j - s_i)(j - i)$ (Theorem 1 exact Monge control, $s = 0$);
2. `sq_span`: $(s_j - s_i)^2$ (Theorem 1 exact Monge control, $s = 0$);
3. `var_const`: $L_2$ constant-mean variance on $s_t$ (Theorem 1 exact Monge control, $s = 0$);
4. `bsearch_log`: $(s_j - s_i)\log_2(j - i + 1)$ (Theorem 2a heavy-tail-driven);
5. `bsearch_ceil`: $(s_j - s_i)\lceil \log_2(j - i + 1) \rceil$ (Theorem 2b universal $\Theta(N \log N)$);
6. `pla_l2`: $L_2$ affine regression residual $\min_{\alpha, \beta} \sum_{t=i}^{j-1} (t - \alpha s_t - \beta)^2$ (evaluated in $O(1)$ per cell from prefix sums in `f64`, with both exact-zero and relative-tolerance `1e-12` thresholds reported);
7. `pla_linf`: $L_\infty$ optimal $\varepsilon$-PLA Chebyshev error $\min_{\alpha, \beta} \max_{t \in [i, j)} |t - \alpha s_t - \beta|$ (computed exactly via upper/lower convex hull of $\{(s_t, t)\}$ on each $[i, j)$ in exact `i128` rational arithmetic over $N \in \{32, 64, 128, 256\}$);
8. `band_locality`: $C_{\text{sq}}(u, v) - \lambda W_{\text{int}}(u, v)$ (Theorem 4 exact $O(N)$ certificate, evaluated at $\lambda$ scaled to target L1d/L2 slab granularity so internal rewards actively compete with $C_{\text{sq}}$);
9. Plus two image-structure objectives reported beside them: `distinct_dest` (Theorem 3 exact anti-Monge on destination-$F$-byte / destination-slab labels) and `img_components` ($\kappa(i, j) = \#$ maximal contiguous intervals in $p([s_i, s_j))$).

**Pinned corpora (SHA-256 verified before running; identical to #2109 and #2135):**
- `wikidata.bz2` (rebuilt from `origin/bench-data` `a0692452`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, held-out `116` Open blocks; deterministic prefix windows sampled across blocks `0, 19, 38, 57, 76, 95` — 6 stratified blocks — for `fl_runs`, `lf_runs`, and `top3_raw` return bands);
- `docs_md` (`ae6b9f59...`, `2fed5f18`, 4 stratified blocks `0, 4, 8, 12`);
- `src_rs` (`dd3329e2...`, `2fed5f18`, 4 stratified blocks `0, 3, 6, 9`);
- `repo_json` (`d87064ec...`, `2fed5f18`, 4 stratified blocks `0, 3, 6, 10`);
- 4 synthetic $B$-band bijections (`uniform`, `zipf_clustered`, `piecewise_regime`, `sawtooth_e16`).

**Frozen Q1 classification rule (pre-data):**
An objective is classified on a corpus as:
- **EXACT MONGE** iff $s_{\text{all}}(N) = 0$ across all tested $N$;
- **SPARSE NEAR-MONGE (Chen-eligible)** iff $s_{\text{int}}(N) > 0$, empirical scaling exponent $\alpha \le 1.35$, and violation density $s_{\text{int}}(N_{\max}) / \binom{N_{\max}-1}{2} \le 0.05$;
- **DENSELY NON-MONGE (obstruction to Chen's near-Monge DP)** iff violation density exceeds $0.05$ at $N_{\max}$ OR scaling exponent $\alpha \ge 1.65$.
We explicitly test the falsifiable hypothesis that `bsearch_log`, `pla_l2`, and `pla_linf` are NOT unconditionally sparse near-Monge on real heavy-tailed BWT arrays, whereas `band_locality` (Theorem 4) and `bsearch_ceil` (Theorem 2b) ARE unconditionally sparse near-Monge.

### Q2 — Exact Kinetic Monge Tournament-Tree solver verification and scaling benchmark

Implement a reusable, dependency-free, `#![forbid(unsafe_code)]` Rust exact solver `KineticMongeSweep` for:
$$F[v] = \min_{0 \le u < v} \Bigl( F[u] + C(u, v) - \sum_{u \le a < b < v} W_{a, b} \Bigr)$$
in exact `i128` arithmetic (with smallest-index tie-breaking), supporting any constant-time convex Monge oracle $C(u, v)$ (`sq_span` and `lin_dir`) and any list of $r$ positive internal-pair rectangle rewards $(a, b, W)$.

**Frozen Q2 PASS criteria:**
1. **Exactness (mandatory, 0 failures):** `KineticMongeSweep` matches brute-force $O(N^2)$ DP identically (`F[v]` and exact optimal predecessor `parent[v]` for every $v = 1..=N$) on:
   - All `5,913` exhaustive bijections ($n = 1..=7$) for `band_locality` across 3 scales of $\lambda$;
   - `500` seeded random bijections and arbitrary signed-rectangle instances ($N \in [8, 256]$, $r \in [0, 4N]$, including zero-width ties, heavy negative spikes, and adversarial cascades);
   - All real BWT prefix windows ($N = 512$ and $N = 2048$) across all 4 corpora (`wikidata`, `docs_md`, `src_rs`, `repo_json`).
2. **Algorithmic scaling & runtime speedup:** On pinned single-core CPU 0 (`taskset -c 0`, 7 interleaved repeats, baseline x86-64 and `-C target-cpu=native`), `KineticMongeSweep` beats brute-force $O(N^2)$ DP by $\ge 5\times$ at $N = 4096$ (`<= 0.20x` median wall time, zero repeat overlap) on real BWT band-overlap graphs, and solves **full real 900 KiB BWT blocks** ($B \approx 65\text{k}$ on `wikidata`, $B \approx 230\text{k}..330\text{k}$ on dense text/code/JSON, where $O(B^2)$ requires $4 \times 10^9..10^{11}$ cells) in $< 2.0\text{ s}$/block with tracked peak working-set memory $\le 256\text{ B}/B$.

### Q3 — Real-BWT contiguous band-locality product witness vs obstruction

Using `KineticMongeSweep` on full real BWT blocks (`wikidata` 116 held-out blocks, `docs_md` 13 blocks, `src_rs` 10 blocks, `repo_json` 11 blocks — `150` blocks total, exact `i128`), sweep $\gamma$ (the convex slab-size penalty weight in $C(u, v) = \gamma (s_v - s_u)^2$, with $\lambda = 1$ unit per internal row transition so the objective directly trades squared row-span against internal $FL$ transitions) across L1d-target (`~32 KiB` mean slab span) and L2-target (`~256 KiB` mean slab span) regimes.

Compare the **exact global-optimum contiguous slab partition** against two matched-slab-count baselines using the exact same slab count $K$:
- `equal_row`: $K$ equal-row-width contiguous slabs ($n / K$ rows each, aligned to nearest band boundary);
- `equal_band`: $K$ equal-band-count contiguous slabs ($B / K$ bands each).

**Frozen Q3 PASS criterion (locality witness vs scoped obstruction):**
Report exact corpus-level in-slab $FL$ transition fraction $L_{\text{in}} = (\sum_{\text{slab } S} \sum_{x \in S: p(x) \in S} 1) / n$ (and separately non-self-loop cross-band internal transition fraction), mean/max/p95 slab row-span, and optimal objective value vs `equal_row` and `equal_band` at matched $K$.
- **LOCALITY WITNESS:** On at least one corpus at the L2-target regime (`median slab span <= 256 KiB`, `max slab span <= 512 KiB`), the exact near-Monge partition achieves both $L_{\text{in}} \ge 0.50$ (at least half of all $FL$ transitions stay inside the slab) **and** at least `+0.10` (+10 percentage points) absolute gain in $L_{\text{in}}$ over BOTH `equal_row` and `equal_band` at matched $K$.
- **SCOPED LOCALITY OBSTRUCTION:** If real BWT $FL$ permutations are globally well-mixed across $F$-buckets (so even exact global-optimum contiguous slabs achieve $L_{\text{in}} < 0.50$ or gain $< +0.10$ over naive equal slabs at L2-sized slabs), record the exact quantitative obstruction honestly without changing the objective or relaxing the threshold!

## Scope, safety, budget, and validity gates

- **Standalone probe crate:** `research/permutation-product-probes/near-monge-partitions/` (`#![forbid(unsafe_code)]`, public `mibz2` API only, `cargo fmt --check` and `cargo clippy --release -- -D warnings` clean; zero edits to `src/`, root `Cargo.*`, `bench/`, or `frontier/atlas/catalog.json`; zero workstation runs or spending).
- **Finite local budget:** bounded to this session ($\le 2$ active hours, single-core pinned runs on the 2-vCPU Haswell VM; contention gate `max / min <= 1.25` on the `dp_naive` $N = 4096$ control in Q2 timing runs, retaining any contended `VOID` run transparently).
- **Honest limits:** Structural proofs, exact finite verification, exact real-BWT violation census, exact reusable `KineticMongeSweep` primitive, and full-block slab-locality evaluation on VM only. No fabricated decoder price, no unmeasured consumer speedup claim, no i9 evidence, and no change to prior STOPs or catalogue entries (valuation owns catalogue import).
