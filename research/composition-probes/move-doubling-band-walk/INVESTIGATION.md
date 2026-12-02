# Investigation Log: Run-Space Move-Structure Doubling (`Move(LF^k)`) & Variable-Depth Move-Pointer Balancing (`VarMove`)

- **Investigation:** `decoder-composition--move-doubling-band-walk` (programme: `decoder-composition`, `frontier/CAPABILITIES.md`)
- **Hold session:** `c5dc65331095`
- **Base commit (`origin/master`):** `2f59b48b0020f68502809790d4c103fb0528069e` (`mibz2 0.5.23`)
- **Mechanisms:** `runspace-move-doubling-walk`, `variable-depth-move-balancing`
- **Draws on (provenance only):**
  - `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md@2f59b48b` (Theorem 3 run-space fragmentation $r_8/r_1 = 2.00\times$ on Wikidata; open Question #2: band-native move-pointer consumer replacing `v5_band_native_k8`'s shift directory)
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@2f59b48b` (Theorem 1 hybrid labelled product contract; Q1/Q2 corpora and controls)
  - `frontier/atlas/products/2026-12-01-labelled-band-composition.md@2f59b48b` (exact labelled band composition contract)
  - `frontier/DECODER.md@2f59b48b` (10 GB/s destination; v0.5.23 Wikidata x4 reference `174.9 ms`, `S = 140 ms`, `W/8 = 146.9 ms`)
- **Effort & compute budget:** At most 2.0 active hours in this session; local 2-vCPU VM diagnostics only; zero root `src/` edits, zero `frontier/atlas/catalog.json` edits, zero workstation queue spend, `#![forbid(unsafe_code)]` for core safety (any optional prefetched comparison arm explicitly separated and audited).

---

## 1. Frozen Pre-Data Contract, Mathematical Formulation & Decision Rules

### 1.1 Research Question

Can **run-space Move-structure doubling** ($M_1 \to M_2 \to M_4 \to M_8 \to M_{16}$ built directly from `L`-runs via $O(r_k)$ interval composition and child-pointer relinking, with **zero `4n` table**, **zero dictionary indirection**, **zero `memcpy`**, and **$k$-predecessor/successor sentinel multi-lane inline-word walk**) and **variable-depth Move-pointer balancing** (`VarMove`, proving and enforcing the $d > K_{\max}$ overlap-multiplicity theorem on selective/Weiner certified bands) construct and consume multi-byte BWT inversion fast enough to beat or complement `mibz2::bwt::OpenCells` and `mibz2::bwt::Segmented` on paid `C + E` and memory?

### 1.2 Mathematical Theorems (To Be Proved & Exhaustively Verified in Stage 0 Before Any Timing)

Let $L[0..n) \in \Sigma^n$ be any finite array ($n \ge 1$; no single-cycle, primitive, or valid-BWT assumption), with counts $C_{\text{cnt}}[c]$, exclusive prefix sums $C[c] = \sum_{b < c} C_{\text{cnt}}[b]$, and standard Last-to-First bijection $q(i) = \text{LF}(i) = C[L[i]] + \text{rank}_{L[i]}(L, i)$. Walking $q$ from `orig_ptr` yields the RLE1-coded block bytes in reverse: $\text{out}[n - 1 - t] = L[q^t(\text{orig\_ptr})]$ for $t = 0, \dots, n-1$ (repeating the period-$m$ cycle when the orbit of `orig_ptr` has length $m < n$, matching `mibz2::bwt::walk_back`).

1. **Theorem 1 (Exact $O(r_k)$ Run-Space Move Doubling via Child-Pointer Relinking):**
   - **Base $M_1 = \text{Move}(q)$:** Maximal $L$-runs partition $[0, n)$ into $r_1 = r$ disjoint affine intervals $B_j = ([a_j, a_j + \ell_j), b_j = q(a_j), w_j = L[a_j])$. Because $q$ is strictly increasing within each character bucket $c$, counting-sorting the $r$ runs by $c$ orders them identically by destination $b_j$. One $O(r)$ two-pointer merge against source starts $a_i$ computes `(dest_band[j], dest_off[j])` with zero sorting and zero $O(n)$ arrays.
   - **Doubling $M_{2k} = M_k \circ M_k$:** Given $M_k$ with $m_k$ bands $(a_j, \ell_j, \text{db}_j, \text{doff}_j, w_j)$ where $w_j$ packs the $k$ bytes $(L[q^{k-1}(x)], \dots, L[x])$ in forward little-endian output order:
     - For each band $j \in [0, m_k)$, record `first_child[j] = out.len()` and walk target bands $b = \text{db}_j, \text{db}_j + 1, \dots$ covering $\ell_j$ rows (starting at offset `off = doff_j`). Each overlap piece of length $h = \min(\text{rem}, \ell_b - \text{off})$ emits one band of $M_{2k}$ with forward-ordered word `w_2k = (w_j << (8k)) | w_b` (zero `bswap`!) and intermediate $M_k$-destination `(db_b, doff_b + off)`.
     - **Zero-sort relinking:** For each new band of $M_{2k}$ with intermediate $M_k$-destination `(db, doff)`, first advance `db` across $M_k$ while `doff >= len_k[db]`, then scan contiguous children `c = first_child[db]..` while `doff >= len_2k[c]`.
     - **Exactness & conservation:** Every `len == 1` band in $M_k$ never splits (emits 1 band of `len == 1` with doubled word length $2k$); $m_{2k} \le \min(n, 2 m_k - 1)$ and $r_k \le \min(n, 1 + k(r - 1))$. Because $q^k$ is a bijection, standard Nishimoto–Tabei $d$-balancing applies verbatim to $M_k$ for any $d \ge 2$ (overlap multiplicity $\mu \equiv 1$), guaranteeing $\le 2d$ fast-forward steps per jump in $O(m_k)$ bands.
2. **Theorem 2 (Pigeonhole $k$-Successor Sentinel Multi-Lane Theorem for Arbitrary $q^k$ Walks):**
   - For any finite bijection $q$ on $[0, n)$, any step depth $k \ge 1$, any $L \ge 1$ distinct start rows $s_0, \dots, s_{L-1}$ (with $s_0 = \text{orig\_ptr}$ and arbitrary $\gcd(n, k) \ge 1$), let each lane $m$'s guard set be $G_m = \{q^r(s_m) : 0 \le r < r_{\max}(m)\}$ where $r_{\max}(m) = \min(k, \min\{t \ge 1 : q^t(s_m) \in \{s_0, \dots, s_{L-1}\}\})$ (computed in $O(k)$ single steps using $M_1$, zero inverse map $FL$ required).
   - Split the band in $M_k$ containing each $g = q^r(s_m) \in G_m$ so $g$ sits in its own `len == 1` band marked `STOP(lane = m, rem = r)` (at most $L \cdot k$ splits).
   - **Exactness:** If $r_{\max}(m) < k$, lane $m$'s entire arc has length $r_{\max}(m) < k$ and is emitted directly during guard construction. Otherwise, walking lane $m$ from $s_m$ via $M_k$ emits $k$ bytes per step until landing on a `STOP(lane = m', rem = r)` band; rewinding the lane's output cursor by exactly `rem` bytes yields the exact arc $[s_m, s_{m'})$ with zero tail-step loop, zero missed sentinels across any $\gcd(n, k)$, and exact periodic/multicycle `repeat_cycle` semantics when stitching from lane $0$.
3. **Theorem 3 (Variable-Depth Move Balancing Bound & Sharpness Counterexample):**
   - Let $[0, n)$ be partitioned into $M_0$ disjoint certified affine bands $B_j = (I_j, \Delta_j, k_j, w_j)$ with variable step depths $k_j \in \{1, \dots, K_{\max}\}$ and target intervals $J_j = q^{k_j}(I_j)$.
   - **Part A (Overlap-Multiplicity Bound):** Because $q^k$ is a bijection for each fixed $k$, every row $y \in [0, n)$ belongs to at most $\mu(y) \le K_{\max}$ target intervals $J_j$, and $\sum_j |J_j| = n$.
   - **Part B (Termination & Linear Space for $d > K_{\max}$):** Let $c(J_j) = |\{i : a_i \in J_j\}|$ be the number of source-band starts strictly or inclusively inside $J_j$, and define the potential $\Psi = \sum_j \max(0, c(J_j) - d)$. Splitting any band $j$ with $c(J_j) \ge 2d$ at its median covered start reduces $j$'s contribution to $\Psi$ by at least $d$, while the single new source boundary $a_{\text{new}}$ lies in at most $\mu(a_{\text{new}}) \le K_{\max}$ target intervals $J_{j'}$, increasing $\Psi$ by at most $K_{\max}$. Hence $\Delta \Psi \le -(d - K_{\max}) \le -1$ whenever $d > K_{\max}$, guaranteeing termination in at most:
     $$S \le \frac{\Psi_0}{d - K_{\max}} \le \frac{K_{\max}}{d - K_{\max}} M_0$$
     splits, $O(M_0)$ total bands, and worst-case $\le 2d$ fast-forward steps per jump with zero binary search.
   - **Part C (Sharpness / Necessity Counterexample for $d \le K_{\max}$):** Construct an explicit finite variable-depth family ($K_{\max} = 2, d = 2$) proving that $\Delta \Psi$ can fail to decrease and balancing splits can cascade when $d \le K_{\max}$.

### 1.3 Frozen Controls, Challengers & Corpora

- **Exactness suite (Stage 0, mandatory 0 failures before timing):**
  - All `510` binary arrays $L$ ($n = 1..=8$) and all `363` ternary arrays $L$ ($n = 1..=5$) across $k \in \{1, 2, 4, 8, 16\}$ (including $k > n$, periodic, multicycle, fixed-point, and all $\gcd(n, k)$ values) and multi-lane counts $L \in \{1, 2, 4, 8, 16\}$.
  - `500` seeded random multicycle/periodic/skewed arrays ($n \in [9, 4096]$, $\sigma \in \{1, 2, 4, 16, 256\}$).
  - Explicit Theorem 3 variable-depth verification + $d \le K_{\max}$ sharpness counterexample.
  - **100% block-for-block byte-exact parity** against `mibz2::bwt::walk` / `mibz2::decode` on every real corpus block (`wikidata` 233 Open + 198 non-Open/runt = 431 blocks, `text`, `random`, `records`, `runs`, `pattern`, `onebyte`).
- **Pinned Corpora (SHA-256 verified before running):**
  - Primary Open corpus: `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 Open blocks split deterministically into 117 train / 116 held-out matching `#2109`/`#2257`/transport-geometry).
  - Primary dense corpus: `text.bz2` (`ab gen 4`, pinned v0.5.22 source tree).
  - Secondary guards: `random.bz2`, `records.bz2`, `runs.bz2`, `pattern.bz2`, `onebyte.bz2` (`ab gen 4`).
- **Controls (linked directly from `mibz2` with `features = ["moonshot"]`):**
  - `ctrl_mibz2_open`: production `mibz2::bwt::OpenCells` (`invert_runs`)
  - `ctrl_mibz2_segmented`: production `mibz2::bwt::Segmented` (`invert_runs` / `invert`)
  - `ctrl_move_k1_1lane` / `ctrl_move_k1_8lane`: standard 1-byte `Move(LF^1)` (Nishimoto–Tabei baseline)
- **Challenger Variants (frozen before data; all `#![forbid(unsafe_code)]` first):**
  1. **Fixed-Depth Run-Space Move Doubling (`Move(LF^k)`):**
     - `move_k2` ($k = 2$, 1 doubling step, 2 B/step)
     - `move_k4` ($k = 4$, 2 doubling steps, 4 B/step, inline `u32`)
     - `move_k8_p16` ($k = 8$, 3 doubling steps, 8 B/step, 16 B aligned packed `meta: u64 + word: u64`)
     - `move_k8_soa` ($k = 8$, split `nav: [u64; m]` + `words: [u64; m]`, 8 navs/cache line)
     - `move_k16` ($k = 16$, 4 doubling steps, 16 B/step, inline `[u64; 2]`)
     - Lane sweep $L \in \{1, 4, 8, 16\}$ and balancing sweep $d \in \{\infty\text{ (unbalanced)}, 8, 4, 2\}$.
  2. **Variable-Depth Selective Move (`VarMove`, Theorem 3):**
     - Adaptive-depth band-native Move structure (`varmove_k8` / `varmove_sel`): stops doubling bands that would shatter past a split/width budget while doubling wide/low-split bands up to $k \le 8$ (or $16$), balanced with $d > K_{\max}$ per Theorem 3 and walked via multi-lane sentinels (zero binary search, zero shift directory — directly answering `transport-geometry` Question #2).
  3. **End-to-End Paid Pipeline Control:** Full `Runs -> BWT -> RLE1+CRC` timing and memory accounting (charging `build + balance + sentinel + walk + stitch + RLE1+CRC` plus peak/persistent bytes).

### 1.4 Measurement Controls & Frozen Decision Rules

- **Builds:** Both default release (`opt-level = 3`) AND JCC-32B aligned (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).
- **Cache regimes:** Both WARM and 64 MiB L3-COLD eviction sweep.
- **Timing:** Interleaved alternating rounds (`n >= 9` exploratory, `n >= 11` confirmation), pinned CPU 0 (`taskset -c 0`), `CLOCK_THREAD_CPUTIME_ID` (nanosecond thread CPU time, immune to shared-VM wall preemption) alongside monotonic wall time; report median, min..max, geometric mean ratio, and 95% paired log-ratio CI.
- **Frozen Decision Rules (no post-hoc relaxation):**
  - **Stage 0 (Proofs & Exactness):** `0` failures across all exhaustive, seeded, Theorem 3 counterexample, and 100% real-corpus block parity checks.
  - **Stage 1 (Prebuilt Consumer Witness):** Does `Move(LF^k)` ($k \in \{4, 8, 16\}$) or `VarMove` beat `ctrl_move_k1` by `>= 3.0x` AND beat or match `ctrl_mibz2_open` (`<= 1.00x` prebuilt `E`, `<= 2.5 MiB/blk` persistent memory) on `116` held-out `wikidata` Open blocks, AND eliminate `v5_band_native_k8`'s shift-directory `E` penalty (`<= 0.40x` of shift-directory `E`)?
  - **Stage 2 (Paid Online `C + E` Challenger):**
    - **PASS (strong paid challenger):** Paid `C + E` achieves `<= 0.95x` `ctrl_mibz2_open` on `116` held-out `wikidata` Open blocks OR `<= 0.95x` `ctrl_mibz2_segmented` on `text` in both default and JCC-32B builds, with persistent memory `<= 1.15x` control and 0 guard regressions (`> 1.10x` on `random`/`records`/`runs`/`pattern`/`onebyte` after route gating).
    - **PARTIAL / CONDITIONAL (capability / prebuilt-or-component win):** Prebuilt `E` beats `ctrl_mibz2_open` (or `C` beats prior band-native constructors by `>= 5x`), while paid `C + E` stays above `ctrl_mibz2_open` -> diagnose exact `C` vs `E` locus (build, relink, balance, walk, cache misses) and test one distinct rescue mechanism (e.g., fused build+relink, unbalanced/lazy balance, SoA layout, or `VarMove` shatter-cap) within budget.
    - **SCOPED OBSTRUCTION:** After distinct rescue variants, paid `C + E` remains `> 1.05x` `ctrl_mibz2_open` on `wikidata` AND `> 1.05x` `ctrl_mibz2_segmented` on `text` -> record exact cost breakdown (`ns/band`, `ff/step`, `r_k/r_1`, cache-line traffic) and exact remaining headroom or impossibility boundary honestly.

---

## 2. Append-Only Execution Log

*(Appended strictly chronologically after Stage 0 verification and measurements.)*
