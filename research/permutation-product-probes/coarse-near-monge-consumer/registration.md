# Registration: Coarsened near-Monge partitioning and paid BWT walk consumers

Frozen on 2 December 2026 on `origin/master` `2f59b48b0020f68502809790d4c103fb0528069e` before any implementation, corpus build, or timing measurement.

- **Investigation:** `permutation-product-discovery--coarse-near-monge-consumer` (session `f4038409b359`)
- **Draws on (provenance):**
  - `frontier/atlas/products/2026-12-02-near-monge-permutation-partitions.md@2f59b48b0020f68502809790d4c103fb0528069e`
  - `research/permutation-product-probes/near-monge-partitions/src/lib.rs@2f59b48b0020f68502809790d4c103fb0528069e`
  - Owner direction (2 December 2026) in `frontier/claims/permutation-product-discovery.toml`: use an expensive exact structural optimiser as a reference oracle for cheaper coarsened construction/selection, suppress core-and-dust fragmentation, compare against size-matched simple controls, and expose whether the locality objective predicts real paid consumer value across the construction–consumption–memory frontier.

## Exact mathematical contract

Let a BWT block have length $n \ge 0$, last column $L[0..n)$, character histogram `cnt[0..256]`, $F$-bucket boundaries $0 = F_0 \le F_1 \le \dots \le F_{256} = n$ ($F_c = \sum_{b < c} \text{cnt}[b]$), primary index `orig_ptr < n` (for $n > 0$), and run-length encoding `Runs` of $L$ ($r \le n$ maximal runs). Define the forward BWT bijection $FL : [0, n) \to [0, n)$ by $FL(F_c + k) = \text{position of } k\text{-th } c \text{ in } L$, its inverse $LF = FL^{-1}$, and the $B \le r$ maximal contiguous affine bands $I_t = [s_t, s_{t+1})$ of $FL$.

1. **Exact coordinates, labels, and cycles:** Every contiguous partition $\mathcal{P} = \{S_0, \dots, S_{K-1}\}$ tiles $[0, n)$ with $0 = a_0 < a_1 < \dots < a_K = n$, $S_k = [a_k, a_{k+1})$. Exact in-slab $FL$ transitions are counted on the exact bijection $FL$:
   $$W_{\text{in}}(\mathcal{P}) := \sum_{k=0}^{K-1} |\{x \in S_k : FL(x) \in S_k\}|, \qquad L_{\text{in}}(\mathcal{P}) := \frac{W_{\text{in}}(\mathcal{P})}{n}.$$
   For any fixed $(\gamma, \alpha, \lambda)$ with $\gamma > 0$, $\alpha \ge 0$, $\lambda > 0$, all exact and coarsened solvers are evaluated on the **identical row-level objective**:
   $$J_{\gamma,\alpha,\lambda}(\mathcal{P}) := \sum_{k=0}^{K-1} \bigl(\gamma |S_k|^2 + \alpha\bigr) - \lambda \, W_{\text{in}}(\mathcal{P}),$$
   so oracle vs coarsened objective gaps are 100% exact in `i128` arithmetic (zero self-loop accounting drift).
2. **Exact consumer output semantics:** Every BWT walk consumer takes `(ll: &[u8], counts: &[u32; 256], orig_ptr: u32)` (and `Runs` extracted in-line or supplied as the existing decoder intermediate, charged in full) and produces `out: Vec<u8>` **bit-identically equal** to `mibz2::bwt::Plain::invert` on:
   - All `150` real BWT blocks across all 4 pinned corpora (`wikidata` 116 held-out Open blocks, `docs_md` 13, `src_rs` 10, `repo_json` 11);
   - Synthetic & adversarial edge cases: $n \in \{0, 1, 2, 3, 7, 16, 65535, 65536, 65537\}$, single-byte constant blocks (`0%` escape), alternating / stride-shifted permutations (`100%` escape), multi-cycle arbitrary bijections ($n = 1..=7$ exhaustive + seeded $n = 200$), `orig_ptr` inside vs outside hot core, and `orig_ptr` or a 4-lane segment stop landing on the intermediate step $FL(x)$ of a 2-step $FL^2$ entry.
3. **Full cost accounting:** Every candidate reports separately:
   - `T_select`: discovery + transition-matrix aggregation + DP / core selection time;
   - `T_base_build`: base `T`-vector build time (`build_fl` / `build_lf`);
   - `T_extra_build`: extra table materialisation time (`local_next`/`f_byte` or `hot_fl2` gather + boundary tagging);
   - `T_walk`: prebuilt walk + segment stitch + output write time;
   - `T_total = T_base_build + T_select + T_extra_build + T_walk` (fully paid total);
   - Peak and persistent working-set bytes per block (every array counted: `T`, `local_next`, `f_byte`, `hot_fl2`, segment scratch, DP scratch).

## Theorem 5 (Per-slab fixed penalty preserves KineticMongeSweep exactness)

Let $C_{\gamma,\alpha}(u, v) := \gamma (s_v - s_u)^2 + \alpha$ for $0 \le u < v \le N$ with $\gamma > 0$, $\alpha \ge 0$, and $C_{\gamma,\alpha}(u, u) = 0$. Although the superadditivity diagonal $D_C(i, i+1) = 2\gamma w_i w_{i+1} - \alpha$ becomes negative when $\alpha > 2\gamma w_i w_{i+1}$, every interior quadrangle ($0 \le i < i+1 < j < N$) satisfies $D_C(i, j) = 2\gamma w_i w_j > 0$ identically. Furthermore, in `KineticMongeSweep::pull`, any two competing active rows satisfy $0 \le u_l < u_r < \text{cur\_v} \le v \le N$, so all four evaluations in the crossing difference
$$g(v+1) - g(v) = \bigl[C(u_r, v+1) - C(u_r, v)\bigr] - \bigl[C(u_l, v+1) - C(u_l, v)\bigr] = -2\gamma(s_{u_r} - s_{u_l})(s_{v+1} - s_v) < 0$$
have strictly positive span ($u < v$), cancelling $\alpha$ identically. Hence $g(v)$ remains strictly decreasing for all $v \ge \text{cur\_v}$ and `KineticMongeSweep` computes the **exact global optimum** for every $\alpha \ge 0$ in $O((N + r) \log^3 N)$ time.

## Pinned corpora (SHA-256 verified before running)

Identical to `2026-12-01-kgram-flat-frontier.md` and `2026-12-02-near-monge-permutation-partitions.md`:
- `wikidata.bz2` (from `origin/bench-data` `a0692452`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): 116 held-out Open blocks (`104,398,845` B, blocks `117..233` of the 233 Open-admitted blocks; first 117 held as train split, never used for headline numbers);
- `docs_md-base.bz2` (`2fed5f18`, SHA-256 `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`): 13 blocks (`11,469,536` B, `0/13` Open);
- `src_rs-base.bz2` (`2fed5f18`, SHA-256 `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`): 10 blocks (`8,174,142` B, `0/10` Open);
- `repo_json-base.bz2` (`2fed5f18`, SHA-256 `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`): 11 blocks (`9,459,265` B, `0/11` Open).

Stratified 24-block exact-oracle panel (for full $B$-band `KineticMongeSweep` comparisons where single-block solves take `0.16–1.04 s`):
- `wikidata`: 12 evenly spaced held-out blocks (indices `0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110`);
- `docs_md`: 4 blocks (`0, 4, 8, 12`); `src_rs`: 4 blocks (`0, 3, 6, 9`); `repo_json`: 4 blocks (`0, 3, 6, 10`).
All fast coarsened solvers and all consumer benchmarks run on **all 150 blocks**.

## Frozen empirical questions and strict C2 decision rules

### Q1 — Theorem 5 verification & core-and-dust suppression via per-slab penalty $\alpha$

1. **Exhaustive verification (`0` failures required):** `KineticMongeSweep` with `PenalizedSqSpanOracle(gamma, alpha)` matches `dp_naive` bit-identically on `dp` and `parent` across all `5,913` bijections ($n = 1..=7$, 3 $(\gamma, \alpha)$ regimes) and `300` seeded random instances ($N \in [8, 128]$, including large $\alpha$ forcing $K = 1, 2, 3$).
2. **Core-and-dust suppression on real BWT blocks:** On the 24-block exact-oracle panel at both the L2-core scale ($\lambda = n/2$, $\gamma = 1$) and half-block scale ($\lambda = n$, $\gamma = 1$), sweep $\alpha / (\lambda n) \in \{0, 0.002, 0.005, 0.01, 0.02, 0.05\}$.
- **Frozen Q1 PASS:** `0` exactness mismatches, AND at least one $\alpha > 0$ reduces median slab count $K$ by $\ge 50\times$ vs $\alpha = 0$ (raising median slab span to $\ge 32\text{ KiB}$) while retaining $\ge 95\%$ of the $\alpha = 0$ exact $L_{\text{in}}$ across all 4 corpora at the $\lambda = n$ scale.

### Q2 — Coarsening frontier: exact oracle vs direct run-space alphabet / sub-bucket / grid DP

Build four fast exact coarsened solvers and compare against `oracle_kinetic` (band-level exact DP at matched $(\gamma, \alpha)$) and size-matched controls (`eq_row(K)` and `HHI` null):
- `alpha_dp`: exact $O(M^2)$ DP over active alphabet boundaries ($M \le 256$), transition matrix $W_{LF}[c, c']$ accumulated directly from `Runs` in $O(r + 256)$ with zero `T`-vector;
- `alpha_split_dp`: exact $O(M'^2)$ DP over alphabet boundaries with any bucket $> 32,768$ rows split evenly into $\le 32,768$-row sub-buckets ($M' \le 320$), transition matrix accumulated directly from `Runs` + running `occ[c]` in $O(r + M')$ with zero `T`-vector;
- `grid256_dp` / `grid512_dp`: exact $O(G^2)$ DP over uniform row grids ($G \in \{256, 512\}$), accumulated via the same $O(r)$ run-space pass.

Verify bit-exactness of run-space $W_{LF}^T == W_{FL}$ against explicit $FL$ on all 150 blocks (`0` mismatches). Measure single-core pinned timing (`taskset -c 0`, $n = 7$ repeats) and peak scratch memory.

- **Frozen Q2 PASS:** `alpha_split_dp` retains $\ge 95\%$ of `oracle_kinetic`'s exact $L_{\text{in}}$ across all 4 corpora on the 24-block exact-oracle panel (at the dust-free penalized regime from Q1), at $\ge 500\times$ faster selection+aggregation time than `oracle_kinetic` ($< 1.0\text{ ms/block}$ mean on `wikidata`, $\le 1\text{ MiB}$ scratch). Also report whether `alpha_split_dp` beats `grid256_dp` at matched candidate count.

### Q3 — Causal locality-to-consumption test on exact paid BWT walk consumers

Build and verify two distinct `#![forbid(unsafe_code)]` exact BWT consumers in **1-lane** and **4-lane segmented** modes (matching `mibz2::bwt::Segmented`'s 4-lane pseudo-random segment-start + bitmap + stitch architecture):

1. **Consumer A — All-Slab `u16` Local-Offset + Escape (`slab_u16`):**
   - Width-capped exact partition ($|S_k| \le 65,535$ rows): `local_next: Vec<u16>` (`2n` B) + `f_byte: Vec<u8>` (`1n` B) + `0xFFFF` escape to `t_cold: Vec<u32>` (also reporting the compact escape-table byte count vs full `t_cold`).
   - Compare partitioners driving the **exact same consumer**: `slab_u16(alpha_split_dp)` (width-capped exact DP maximizing $L_{\text{in}}$) vs `slab_u16(eq_64k)` (naive fixed `65,535`-row uniform slabs) vs `ctrl_u32` (standard `4n` `u32` `T` walk).
2. **Consumer B — L2-Resident Hot-Core Selective $FL^2$ (`hotcore_fl2`):**
   - For a single contiguous hot core $H = [a, b)$ of fixed width $W \in \{65,536, 131,072\}$ rows (using `W = 65,536` primary = `512 KiB` `Vec<u64>`, and `W = 32,768` = `256 KiB` L2-resident variant, plus `W = 131,072` = `1 MiB` diagnostic), materialise `hot_fl2: Vec<u64>` ONLY on $x \in H$: each entry packs `(next2 << 17) | (single_step_flag << 16) | (b1 << 8) | b0`, executing 2 BWT steps in 1 dependent load inside $H$ (falling back to 1 step on `orig_ptr` / segment-start intermediate collisions, and falling back to `T[x]` outside $H$).
   - **Exact causal matched-width controls (holding $W$, memory bytes, and visit count $W/n$ 100% identical while varying ONLY $p_{\text{stay}}(H) = |\{x \in H : FL(x) \in H\}| / |H|$):**
     - `hotcore_fl2_opt`: max-$p_{\text{stay}}$ contiguous window of width $W$ found from run-space `alpha_split` matrix;
     - `hotcore_fl2_mid`: naive midpoint window $[n/2 - W/2, n/2 + W/2)$;
     - `hotcore_fl2_low`: min-$p_{\text{stay}}$ contiguous window of identical width $W$ (causal negative control);
     - `ctrl_u32`: standard `4n` `u32` `T` walk;
     - `full_fl2`: full-block $FL^2$ (`8n` B, full build cost — upper bound reference).

**Timing contract:** Pinned CPU 0 (`taskset -c 0`), $n = 9$ interleaved rotated repeats per corpus per build (`base` x86-64 and `jcc32` `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), both **WARM** (per-block repeated) and **L3-COLD** (explicit 48 MiB L3 eviction sweep before each timed corpus pass), measuring `CLOCK_THREAD_CPUTIME_ID` and wall time; paired median ratios with exact 95% order-statistic CI (`[sorted[1], sorted[7]]`, 96.1% two-sided).

**Frozen C2 decision rules:**
- **Q3a (Causal locality-to-consumption effect):** Confirmed if EITHER `hotcore_fl2_opt` beats matched-width `hotcore_fl2_low` (`CI upper < 0.98x` in prebuilt walk OR fully paid build+walk) OR `slab_u16(alpha_split_dp)` beats `slab_u16(eq_64k)` (`CI upper < 0.98x`), on $\ge 2/4$ corpora across both `base` and `jcc32`. Otherwise record a **CAUSAL NULL / SCOPED OBSTRUCTION** quantifying the exact residual.
- **Q3b (Prebuilt 4-lane consumer witness):** Confirmed if any coarsened consumer beats `ctrl_u32_4l` (`CI upper <= 0.95x` across both `base` and `jcc32`) in prebuilt 4-lane walk (warm or L3-cold).
- **Q3c (Paid total-cost witness):** Confirmed if, charging `T_base_build + T_select + T_extra_build + T_walk` vs `ctrl_u32_4l`'s `T_base_build + T_walk`, any candidate achieves `CI upper <= 0.97x` across both `base` and `jcc32` with peak working-set memory $\le 1.25\times$ `ctrl_u32`.

## Scope, safety, and finite budget

- Standalone crate `research/permutation-product-probes/coarse-near-monge-consumer/` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release -- -D warnings`, public `mibz2` + read-only `near-monge-partitions` dependencies).
- Zero edits to `src/`, root `Cargo.*`, `bench/`, `frontier/atlas/catalog.json`, or prior receipts.
- Finite budget: $\le 3$ active hours on this 2-vCPU Haswell VM (`2.30 GHz`, 32 KiB L1d, 256 KiB L2, 45 MiB L3, AVX2+BMI2). Local VM timings are diagnostic only, never i9-10900K adoption claims.
