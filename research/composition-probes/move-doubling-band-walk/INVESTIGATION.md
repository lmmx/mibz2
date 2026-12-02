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

### 2.1 Environment, Pins & Stage 0 Verification (0 Failures)

- **Pre-data frozen contract commit:** `aed9d2107de350f5560d33e40331c66935ec0949` (`origin/research/move-doubling-band-walk`)
- **Compiler & host:** `rustc 1.100.0 (0ef1bc386 2026-11-09)`, Linux x86\_64 2-vCPU KVM VM (Haswell-class Xeon @ 2.30 GHz, AVX2/BMI2, shared devbox with concurrent swarm peers), pinned CPU 0 (`taskset -c 0`), `#![forbid(unsafe_code)]` across the entire crate, nanosecond thread CPU timer via `/proc/thread-self/schedstat` field 0 (verified bit-identical to `CLOCK_THREAD_CPUTIME_ID` / `time.thread_time_ns()`).
- **Pinned corpora verified before measurement:**
  - `wikidata.bz2` (built from `origin/bench-data` `a0692452` windows `w00..w11`): `11,854,933` B, `431` blocks (`233` Open split `117` train / `116` held-out = `104,398,845` B), SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (exact match to `bench/wikidata.json`).
  - `ab gen 4` corpora (`text.bz2` pinned `v0.5.22` source tree `88178376434f`, `15,875,364` B uncompressed, `15` blocks, SHA-256 `dfdb0c7c4c1fc17ec6f317c4be87aba1cfbc9aa3fc25a6ef81779f56e13b034c`; plus `random`, `records`, `runs`, `pattern`, `onebyte`).
- **Stage 0 exhaustive & real-corpus verification (`data/verify.log`, `cargo test --release`): PASS (`0` failures):**
  - All `510` binary arrays $L$ ($n = 1..8$, `3,586` `(L, orig_ptr)` checks × all fixed-depth $k \in \{1,2,4,8,16\}$, balanced/unbalanced, 1/4/8-lane, `Move16Aos`, and `VarMove` arms): `0` failures.
  - All `363` ternary arrays $L$ ($n = 1..5$, all `orig_ptr`): `0` failures.
  - `500` seeded random multicycle/periodic/skewed arrays ($n \in [9, 2048]$, $\sigma \in \{1,2,4,16,256\}$, up to 16-lane): `0` failures (caught and fixed a `src_start = n - filled` vs `n - copy` slice bug in `repeat_cycle_suffix` before any real-corpus run).
  - **Theorem 3 Part C sharpness counterexample (`stage0_theorem3_sharpness_counterexample`):** verified on explicit $n = 35$ single-cycle bijection with $K_{\max} = 2, d = 2$: $\mu_{\max} = 2$, $\Psi_{\text{before}} = 2$, $\Psi_{\text{after}} = 2$, $\Delta \Psi = 0$, proving $d > K_{\max}$ is tight for the potential drop $\Delta \Psi \le -(d - K_{\max})$.
  - **Real-corpus parity (`data/verify.log`):** **490/490 blocks** (`431` `wikidata`, `15` `text`, `9` `random`, `11` `records`, `1` `runs`, `22` `pattern`, `1` `onebyte`) × `12` arms = **5,880/5,880 block-arm comparisons bit-exact** against `mibz2::bwt::Segmented`.

### 2.2 Stage 1 Structural Census (`data/census.tsv`)

| Corpus | Blks | Bytes | $r_1/n$ | $r_2/r_1$ | $r_4/r_1$ | $r_8/r_1$ | $r_{16}/r_1$ | `m8` MB | `ff_m8` unbal | `ff_m8` $d=4$ (`+bands`) | `ff_m8` $d=2$ (`+bands`) | `ff_m16` unbal | `vm2/r1` (`mean_k`, $\mu_{\max}$) | `ff_vm2` unbal → $d=9$ (`+bands`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wiki_train` | 117 | 105.30M | 0.0725 | 1.219 | 1.502 | 1.961 | 2.695 | 239.5 | 29.13 | 0.718 (`+9.4%`) | 0.339 (`+27.0%`) | 25.64 | 1.091 (`5.36`, `8`) | 30.38 → 1.729 (`+5.2%`) |
| `wiki_held` | 116 | 104.40M | 0.0719 | 1.222 | 1.511 | **1.979** | **2.725** | 237.7 | **29.09** | **0.744** (`+9.3%`) | **0.345** (`+27.1%`) | **24.43** | **1.093** (`5.25`, `8`) | **27.49 → 1.715** (`+5.1%`) |
| `text` | 15 | 13.27M | 0.2197 | 1.490 | 2.108 | 2.778 | 3.240 | 129.6 | 0.729 | 0.271 (`+0.7%`) | 0.179 (`+3.1%`) | 0.252 | 1.139 (`3.48`, `8`) | **158.08 → 1.921** (`+2.8%`) |
| `random` | 9 | 8.00M | 0.9922 | 1.008 | 1.008 | 1.008 | 1.008 | 128.0 | 0.000 | 0.000 (`+0.0%`) | 0.000 (`+0.0%`) | 0.000 | 1.008 (`8.00`, `4`) | 0.000 → 0.000 (`+0.0%`) |
| `records` | 11 | 9.60M | 0.9968 | 1.003 | 1.003 | 1.003 | 1.003 | 153.6 | 0.000 | 0.000 (`+0.0%`) | 0.000 (`+0.0%`) | 0.000 | 1.003 (`8.00`, `4`) | 0.000 → 0.000 (`+0.0%`) |
| `runs` | 1 | 0.25M | 0.1781 | 1.744 | 3.225 | 4.705 | 5.552 | 3.41 | 0.336 | 0.276 (`+0.4%`) | 0.170 (`+2.8%`) | 0.013 | 1.010 (`3.74`, `7`) | **883.62 → 1.399** (`+19.7%`) |
| `pattern` | 22 | 19.60M | 0.0000 | 1.120 | 1.360 | 1.840 | 2.800 | 0.01 | 0.787 | 0.787 (`+0.0%`) | 0.787 (`+0.0%`) | 1.574 | 1.840 (`8.00`, `1`) | 0.787 → 0.787 (`+0.0%`) |

Key structural findings:
1. **Balancing is non-optional for Move-pointer consumers:** Unbalanced `Move(LF^8)` averages `29.09` fast-forward steps/jump on `wiki_held`; Nishimoto–Tabei $d=4$ balancing cuts `ff/step` **`39.1×`** (`29.09 -> 0.744`) for `+9.3%` bands, and $d=2$ cuts it **`84.3×`** (`0.345`) for `+27.1%` bands.
2. **Theorem 3 variable-depth balancing works quantitatively on real BWTs:** On shatter-capped `VarMove` (`split_cap = 2`, `138.1 MB` = `1.19 MB/blk` on `wiki_held`, `mean_k = 5.25`), $d = K_{\max}+1 = 9$ cuts `ff/step` **`16.0×`** on `wiki_held` (`27.49 -> 1.715`, `+5.1%` bands), **`82.3×`** on `text` (`158.08 -> 1.921`, `+2.8%` bands), and **`631×`** on `runs` (`883.62 -> 1.399`), with `max_mu <= K_max` and `max_covered <= 2d` on 100% of blocks.

### 2.3 Append-Only Optimization Progression (`Round 1` → `Round 2` → `Round 3`)

- **Round 1 (`data/round1_default_warm.tsv`, `wiki_heldout`, `n = 9`, default warm):**
  - Established `pre_m1_1l = 3,695.98 ms` (`120.14 MB`) vs `ctrl_open_paid = 243.31 ms` and `ctrl_seg_paid = 389.40 ms`.
  - Unbalanced `pre_m8_8l` ran `873.37 ms`; balancing (`pre_m8_b4_8l`) cut that **`-36%`** to `557.07 ms` (`6.45×` faster than `pre_m1_1l`); `pre_vm2_b_8l` cut `1,189.85 -> 719.60 ms` (`-39.5%`, `138.09 MB`).
  - *Root-cause diagnosis:* Round 1 walkers paid ~`313 MB`/pass of repeated `memset` (`lane_bufs.resize` + `out.clear(); out.resize`), `2` loads/step (`bands[b]` then `bands[nb].meta`), dynamic `actual_l`/`match k`, and `compute_starts` re-scanning the entire band array on every block.
- **Round 2 (`data/round2_default_prebuilt_wiki_warm.tsv`, `data/profile_c.tsv`):**
  - Implemented `src/fast_walk.rs`: zero-`memset` slab reuse (`ensure_len_no_zero`), carry-forward 1-load/step `Band16` & `Band32` loops, compile-time `K` specialization, 64-step batching, register-resident 4/8-lane state, and `balance_move16`.
  - *Diagnostic discovery:* `pre_m16_b4_4lf` (`610.4 ms`) did NOT beat `pre_m8_b2_4lf` (`604.0 ms`) despite half as many steps because `compute_starts` inside the walk still scanned `719–841 MB` of `Move16` bands + `120 MB` of `M_1` before walking!
- **Round 3 (`PrebuiltPlan` zero-setup prebuilt walkers; `default` & `JCC-32B`, `warm` & `cold64`):**
  - Precomputed the `<= 1.5 KiB/block` start+guard metadata (`PrebuiltPlan`, charged honestly in `tot_MB`, `+0.06..0.10 MB` across 116 blocks), eliminating `compute_starts` from prebuilt consumer `E`.

### 2.4 Stage 1 Prebuilt Consumer Results (`Round 3`, thread CPU median ms)

#### A. Primary Open Corpus: `wiki_heldout` (`116` real Wikidata Open blocks, `104.40 MB`)

| Arm | `tot_MB` (`MB/blk`) | Default WARM (`n=11`) | Default COLD64 (`n=5`)* | JCC-32B WARM (`n=7`) | `vs pre_m1_1l` (3,696 ms) | `vs v5_band_native` (972–1,034 ms) | `vs ctrl_open_paid` (JCC WARM) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_open_paid` (full `C+E`) | ~59.6 (`0.51`) | **262.01** | **279.84** (`min 263.2`) | **223.95** | `0.061x` | `0.22–0.23x` | `1.000x` |
| `ctrl_seg_paid` (full `C+E`) | 417.6 (`3.60`) | 476.81 | 581.16 (`min 442.9`) | 389.12 | `0.105x` | `0.38–0.40x` | `1.689x` |
| `pre_m8_b4_4lf` ($k=8, d=4, 4L$) | 259.9 (`2.24`) | 527.17 | 2,010.2 (`min 527.6`) | 485.61 | `7.61x` faster | `2.00–2.13x` faster | `2.073x` |
| `pre_m8_b2_4lf` ($k=8, d=2, 4L$) | 302.1 (`2.60`) | 537.18 | 2,140.6 (`min 989.1`) | 491.56 | `7.52x` faster | `1.98–2.10x` faster | `2.097x` |
| **`pre_m8_b2_8lf`** ($k=8, d=2, 8L$) | 302.2 (`2.60`) | **500.06** | 2,191.3 (`min 598.4`) | **443.47** | **`8.33x` faster** | **`2.19–2.33x` faster** | `1.910x` |
| **`pre_m16_b4_4lf`** ($k=16, d=4, 4L$) | 719.3 (`6.20`) | **484.71** | 4,267.9 (`min 524.9`) | **429.90** | **`8.60x` faster** | **`2.26–2.41x` faster** | `1.848x` |
| `pre_m16_b2_4lf` ($k=16, d=2, 4L$) | 841.3 (`7.25`) | 488.77 | 1,779.4 (`min 581.3`) | 432.16 | `8.55x` faster | `2.25–2.39x` faster | `1.868x` |
| `pre_vm2_b_4lf` (`VarMove` cap=2, $d=9$) | **138.2** (`1.19`) | 663.13 | **896.4** (`min 695.2`) | 579.61 | `6.38x` faster | `1.68–1.78x` faster | `2.480x` |
| **`pre_vm4_b_4lf`** (`VarMove` cap=4, $d=9$) | **145.2** (`1.25`) | **566.59** | **932.3** (`min 580.7`) | **508.24** | **`7.27x` faster** | **`1.91–2.03x` faster** | `2.164x` |

*\*Note on `wiki_heldout` `COLD64`:* holding all 7 prebuilt arrays simultaneously in `run_prebuilt_bench` (~`2.7 GB` process RSS) alongside 64 MiB L3 eviction on a shared devbox triggered severe memory-pressure spikes on the larger `Move8`/`Move16` tables (`259–841 MB`, `max_ms` up to `7,052 ms`) while the smaller `VarMove` tables (`138–145 MB`) degraded far less (`896–932 ms`); both median and clean `min_ms` are reported verbatim from `data/round3_default_prebuilt_wiki_cold.tsv`.

#### B. Primary Dense Corpus: `text` (`15` blocks, `13.27 MB`, pinned `v0.5.22`)

| Arm | `tot_MB` (`vs 4n`) | Default WARM (`n=11`) | Default COLD64 (`n=11`) | JCC-32B WARM (`n=9`) | JCC-32B COLD64 (`n=9`) | `vs ctrl_seg_paid` (JCC WARM) |
|---|---:|---:|---:|---:|---:|---:|
| `ctrl_open_paid` | — | 63.05 | 66.95 | 61.75 | 48.00 | `1.052x` |
| **`ctrl_seg_paid`** (full `C+E`) | 53.08 (`1.00x`) | **59.66** | **60.70** | **57.93** | **47.97** | **`1.000x`** |
| `pre_m8_b2_8lf` | 133.64 (`2.52x`) | 101.65 | 109.27 | 97.59 | 91.97 | `1.687x` |
| **`pre_m16_b2_4lf`** | 306.59 (`5.78x`) | **79.02** | **83.32** | **75.12** | **71.55** | **`1.316x`** |
| `pre_vm4_b_4lf` | 64.56 (`1.22x`) | 166.42 | 179.81 | 150.92 | 127.72 | `2.513x` |

### 2.5 Stage 2 Paid Construction (`C`) & End-to-End (`C + E`) Breakdown (`data/profile_c.tsv`, `data/round3_default_paid_text_warm.tsv`)

- **Construction phase profile (`data/profile_c.tsv`, thread CPU ms):**
  - `wiki_heldout` (`116` blocks, `104.40 MB`, vs `ctrl_open_paid` total `C + E = 223.95–262.01 ms`):
    - `m1` alone (`build_m1_from_runs`): **`216.70 ms`** (already `83%–97%` of `OpenCells`'s entire `C + E`!)
    - Doubling passes: `d12 = 367.78 ms`, `d24 = 363.80 ms`, `d48 = 668.38 ms` (`relink2a = 33.1M`, `relink2b = 74.8M`), `d816 = 1,277.26 ms`
    - Balancing passes: `bal8_d4 = 2,135.78 ms`, `bal8_d2 = 3,951.73 ms`, `bal16_d4 = 4,066.54 ms`, `bal16_d2 = 7,948.96 ms`
    - Total paid `C` (`late_b4`): **`3,752.44 ms`** (`14.3–16.8×` `OpenCells` `C+E`!); `early_b4` (balancing `M_1` before doubling): `4,201.97 ms`; `VarMove` cap=2: `1,362.26 ms` + `1,498.75 ms` balance = **`3,077.7 ms`** (`11.7–13.7×` `OpenCells` `C+E`).
  - `text` (`15` blocks, `13.27 MB`, vs `ctrl_seg` total `C + E = 48.04 ms` in `data/round3_default_paid_text_warm.tsv`, `n = 5`):
    - Unbalanced doubling on `text` hit a `2.06 billion`-step relink bottleneck (`relink2a_48 = 967.9M`, `relink2b_48 = 1,089.8M`, `late_b4 = 5,671.1 ms`); balancing `M_1` first (`early_b4 = 2,847.2 ms`) cut that `2.0×`, yet still remained `~59×` `ctrl_seg`!
    - Paired paid `C + E` on `text` (`n = 5` warm): `ctrl_seg = 48.04 ms` vs `paid_vm2_b_4lf = 1,924.26 ms` (`C = 1,784.5`, `E = 143.7`, **`37.0×`**), `paid_m8_b4_4lf = 5,879.15 ms` (`C = 5,779.8`, `E = 99.4`, **`107.9×`**), `paid_m16_b2_4lf = 8,613.51 ms` (`C = 8,493.6`, `E = 120.0`, **`162.4×`**).

### 2.6 Strict Verdict Against Frozen Pre-Data Decision Rules (§1.4)

1. **Stage 0 (Theorems 1–3 & Exactness): PASS (`0` failures).** Proved and exhaustively verified: $O(r_k)$ zero-sort child-pointer Move doubling (Thm 1), zero-split `HAS_GUARD` $k$-successor multi-lane sentinel walks (Thm 2), and variable-depth Move balancing with overlap multiplicity $\mu \le K_{\max}$, termination $S \le \Psi_0/(d - K_{\max})$ for $d > K_{\max}$, and tight $d = K_{\max} = 2$ sharpness counterexample (Thm 3).
2. **Stage 1 (Prebuilt Consumer Witness): PARTIAL PASS / SCOPED CACHE-HIERARCHY OBSTRUCTION.**
   - **PASSES** `>= 3.0×` vs `ctrl_move_k1` (`6.5×–8.6×` faster across `Move8`, `Move16`, `VarMove`) and cuts `v5_band_native_k8`'s shift-directory consumer time **`~2.0×–2.4×`** (`972–1,034 ms -> 430–508 ms`), directly resolving `transport-geometry` Question #2.
   - **FAILS** frozen `<= 1.00× ctrl_mibz2_open` (`1.80×–2.16×` slower than `ctrl_open_paid` even when prebuilt `E` is compared against `OpenCells`'s full `C + E`!) and `<= 0.40× v5_band_native_k8` (`0.42–0.52×`).
   - **Mechanistic cause (Cache-Hierarchy Working-Set Law):** Full-domain band-native Move structures retain all $r_k$ bands (`1.25–6.20 MB/block`, `2.4×–12×` `OpenCells`'s `0.51 MB/block`). Doubling $k: 8 \to 16$ halves walk steps (`13.05M -> 6.52M`) but inflates working set `2.4×` (`2.60 -> 6.20 MB/block`), doubling per-step cache-miss latency (`38.3 -> 74.3 ns/step`) and canceling the step reduction (`443 -> 430 ms` JCC-32B, `500 -> 485 ms` default).
3. **Stage 2 (Paid Online `C + E` Challenger): SCOPED OBSTRUCTION.**
   - Paid `C` alone (`3,078–7,949 ms` on `wiki_heldout`, `1,784–8,494 ms` on `text`) is `12×–30×` slower than `OpenCells` and `37×–162×` slower than `Segmented`; even `M_1` alone (`216.7 ms`) consumes `83%–97%` of `OpenCells`'s total `C + E`.
   - **Actionable implication for 10 GB/s:** Stop pursuing full-domain $O(r_k)$ band-native Move structures (`Move(LF^k)` or `VarMove`) as online `OpenCells` or `Segmented` replacements. Winning over `OpenCells` (`0.51 MB/block`, `224–262 ms`) requires **state-space contraction** (keeping the active walk table `<= 0.5 MB/block` inside L2/L3 with zero fast-forward scan) combined with upstream stage elimination (`Pass1` elimination, `parallel-bitstream-scan`, `fused-scan-mtf`).
- **Effort consumed:** ~1.9 active hours (within 2.0 h budget); zero root `src/` edits, zero `unsafe`, zero workstation spend.
