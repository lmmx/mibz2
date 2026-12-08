# Pre-Data Registration: Latent Transport Geometry of the Inverse BWT

- **Date:** 2026-12-02
- **Claim:** `permutation-constructor-golf` (session `c7acebd8689f`)
- **Primary motivation:** [`docs/journal/2026-12-02-transport-compressibility.md`](../../../docs/journal/2026-12-02-transport-compressibility.md), [`2026-12-02-selective-partial-contraction.md`](../../../frontier/atlas/products/2026-12-02-selective-partial-contraction.md) (#2257), [`2026-12-02-top3gram-v4-endpoint-induction.md`](../../../frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md) (#2252), [`2026-12-01-labelled-band-composition.md`](../../../frontier/atlas/products/2026-12-01-labelled-band-composition.md), [`2026-11-30-labelled-return-bands.md`](../../../frontier/atlas/products/2026-11-30-labelled-return-bands.md), [`2026-12-02-near-monge-permutation-partitions.md`](../../../frontier/atlas/products/2026-12-02-near-monge-permutation-partitions.md).
- **Standalone path:** `research/permutation-constructor-probes/transport-geometry/` (`#![forbid(unsafe_code)]`; zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`).

## 1. Exact Mathematical Questions & Pre-Registered Structural Findings (Stage 0)

For an arbitrary finite last-column array $L \in \Sigma^n$ ($n \ge 1$) over ordered alphabet $\Sigma$, define $C[c] = |\{i \in [0, n) : L[i] < c\}|$, sorted column $F$, bijection $\text{LF}(y) = C[L[y]] + \operatorname{rank}_{L[y]}(L, y)$, forward navigation $p = \text{FL} = \text{LF}^{-1}$ (emitting $F[x] = L[p(x)]$ on step $x \to p(x)$), and FM boundary map $T_c(t) = C[c] + \operatorname{rank}_c(L, t)$ ($t \in \{0, \dots, n\}$), composed as $T_w = T_{c_1} \circ \cdots \circ T_{c_k}$ for $w = c_1 \cdots c_k$.

Stage 0 (completed prior to any timing) independently verified and established:
1. **Theorem 1 (Arbitrary-$L$ FM Boundary Transport Identity):** For every $L \in \Sigma^n$, $w \in \Sigma^k$ ($k \ge 0$), and $[a, b) \subseteq [0, n)$, $\{x : W_k(x) = w \land p^k(x) \in [a, b)\} = [T_w(a), T_w(b))$, $p^k|_{I(w)}$ is strictly order-preserving, $T_w(t+1) - T_w(t) = \mathbf{1}[t \in p^k(I(w))]$, and $T_w(b) - T_w(a) = b - a$ is both necessary and sufficient for $[T_w(a), T_w(b))$ to translate rigidly onto $[a, b)$ emitting $w$. Verified with `0` failures across all `510` binary $L$ ($n=1..8$: `563,814` occurring-word $k=1..n$ + `459,114` all-word $k=0..\min(n,4)$ checks), all `363` ternary $L$ ($n=1..5$, wrap-around $k \le n+2$), `300` seeded multicycle/periodic $L$, and `3` negative assumption-violation tests.
2. **Theorems 2 & 3 (Zero-Coalesce Run-Space Weiner-Tree Induction):** Left-extending $S(u)$ (maximal affine segments of $p^k|_{I(u)}$, size $m(u)$) against the $r(I(u))$ maximal $L$-runs overlapping $I(u)$ produces exact maximal $S(c \cdot u)$ for all $c \in \Sigma$ jointly in one linear merge of $O(m(u) + r(I(u)))$ work, zero rank queries, zero sorting, zero post-hoc coalescing, obeying exact conservation $\sum_c m(c \cdot u) = m(u) + r(I(u)) - 1 - c_{\text{coinc}}(u)$ and global bound $r_k(L) = \sum_{|w|=k} m(w) \le \min(n, 1 + k(r - 1))$.
3. **Theorem 4 (Adjoint Backward-LF Transport Recurrence):** $p^k(\text{LF}(y)) = p^{k-1}(y)$ and $W_k(\text{LF}(y)) = L[y] \cdot W_{k-1}(y)$ allow computing $p^k$ in $O(n)$ strictly sequential reads and 256-stream sequential bucket writes per depth with zero random `FL` accesses (generalising Kärkkäinen–Kempa–Puglisi DCC 2012 $LF^2$ from fixed $k=2$, $8n$ bytes to variable-length selective shortcuts in $4n$ bytes).
4. **Theorem 5 (FM Binary-Splitting Obstruction & Regime Dichotomy):** Top-down FM binary splitting requires $O(k \cdot m(w) \log(n/m(w)))$ rank queries, which is defeated on dense corpora where Stage 0 measured $\kappa_{\text{trans}}(w) = |I(w)|/m(w) \in [1.64, 2.68]$ (`165M–325M` rank queries vs `55M–75M` FL hops). Explicit adversarial single-cycle BWT families A–D separate frequency, global $r/n$, and word transport compressibility $\kappa_{\text{trans}}(w)$.
5. **Theorem 6 (Monotone Anytime Layered Adjoint Construction):** Writing depth-$k$ shortcuts over depth-$<k$ entries during sequential backward-LF sweeps strictly increases word length without an `assigned_len` array or separate patch pass, maintaining a valid exact product at every intermediate depth.
6. **Theorem 7 (Predecessor-Guarded Bit-31 Sentinel Multi-Lane Stitching):** For `UnifiedTagFl16` (`D <= 2048`, `32 KiB` L1d dict, `n < 2^20`), bit 31 of `base[x]` is free to mark $M$ online segment starts $s_0 = \text{orig\_ptr}, s_1, \dots, s_{M-1}$; reverting each start's $K_{\max}$ immediate predecessors to 1-byte literals guarantees no multi-byte shortcut can jump over a stop sentinel, enabling 100% online 4-lane MLP with exact periodic/multicycle/marked-row semantics and `< 5 us` overhead (eliminating `#2257`'s offline $O(n)$ `compute_4lane_arcs` walk).

## 2. Executable Prototype Variants & Matched Controls

All timed arms are **100% online** from `(L[0..n], counts[256], orig_ptr)` and charge full construction `C` (discovery, selection, transport, table writes, dictionary build, multi-lane sentinel setup) + full consumer `E` (exact decoded output checked byte-for-byte against `mibz2::bwt::walk`) + persistent bytes + tracked peak scratch bytes.

### Controls
- `ctrl_fl_1lane`: standard `build_fl` + 1-lane walk.
- `ctrl_fl_online_4lane`: standard `build_fl` + bit-31 sentinel 4-lane stitched walk (exact matched `4n` online control).
- `ctrl_mibz2_segmented`: production `mibz2::bwt::Segmented::invert` (exact shipped dense-corpus decoder).
- `ctrl_mibz2_open` (on `wikidata` Open blocks): production `mibz2::bwt::OpenCells::invert` (exact shipped Open-regime decoder).
- `ref_2257_bwt` (dev / constructor comparison): `#2257` `select_unified_shortcuts` (`S-BWT`, `D=2048`, `max_len=15`, `tau=4`) FL-chasing constructor + online 4-lane consumer.

### Transport-Geometry Constructor Variants
1. **`v1_adj2_direct`** (Fused Adjoint Depth-2, `k <= 2`, `D <= 2048`): 1 pass `D_1 = FL`, 1 fused pass counting 2-grams, selecting top `1,792` digrams (`tau = 4`), and scattering directly into `base[0..n]` + bit-31 guarded 4-lane consumer.
2. **`v2_adj3_fused`** (Layered Adjoint Depth-3, `k <= 3`, `D <= 2048`): fused depth-2 + selective depth-3 extension of high-yield digram intervals directly into `base[0..n]` using Theorem 6 (zero `fl` chasing, zero `assigned_len`).
3. **`v3_adj4_selective`** (Selective Layered Adjoint Depth-4, `k <= 4`, `D <= 2048`): extends high-yield intervals through depth 3 and 4 via selective sequential adjoint passes.
4. **`v4_weiner_runspace`** (Run-Space Weiner-Tree Transport, Theorem 3, `k <= 6`, `D <= 2048`): builds maximal affine transport segments $S(w)$ purely by run-space merges, selects shortcuts, and fills `base` with certified linear ramps (testing the Open vs dense regime crossover).
5. **`v5_band_native`** (Unified Band-Native Selective Transport, Lead #4 falsifier on `wikidata` Open blocks): materialises ONLY certified affine segments (`src_lo, dst_lo, len, wid`) without a `4n` `base` array, using a shift-directory consumer to measure honest `C`, `E`, and persistent bytes against `ctrl_mibz2_open`.

*Variant iteration rule:* Additional distinct engineering variants within the same transport-geometry family (e.g., adaptive `tau`/depth gating for guards, `D = 4096` vs `D = 2048` dictionary size, or fused `D_1`+`L` layout) may be appended to the investigation log on `wikidata_train20` + dev screens before the frozen confirmation run on `wikidata` held-out (`116` blocks) and all 3 dense corpora.

## 3. Corpora, Splits, Guards & Measurement Contract

- **Pinned corpora (SHA-256 verified before timing):**
  - `wikidata.bz2` (`origin/bench-data` `a0692452`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): `233` Open blocks (`117` train `0..117` for dev screens; `116` held-out `117..233`, `104,398,845` B for confirmation).
  - `docs_md-base.bz2` (`2fed5f18`, SHA-256 `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`): `13` dense blocks (`11,469,536` B, `r/n = 0.3716`).
  - `src_rs-base.bz2` (`2fed5f18`, SHA-256 `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`): `10` dense blocks (`8,174,142` B, `r/n = 0.2890`).
  - `repo_json-base.bz2` (`2fed5f18`, SHA-256 `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`): `11` dense blocks (`9,459,265` B, `r/n = 0.2806`).
- **Deterministic guard corpora (generated from fixed seed `20261202`):**
  - `guard_random` (`8 × 100,000 B` uniform pseudo-random bytes);
  - `guard_runs` (`8 × 200,000 B` long-run BWT blocks);
  - `guard_periodic` (`8 × 100,000 B` periodic / multicycle BWT blocks).
- **Execution & timing:** 2-vCPU Haswell KVM VM, pinned CPU 0 (`taskset -c 0`), `rustc 1.99.1`, both baseline x86-64 and `-C target-cpu=native` builds, both `WARM` and `COLD_64M` (`64 MiB` cache eviction), `n = 7` interleaved order-rotating rounds for confirmation (`n = 5` for dev/guard). Primary metric: nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0, `#![forbid(unsafe_code)]`), with wall time logged alongside. A cell is `VALID` iff control `C+E` `cpu_spread = max/min <= 1.25` (at most one retry if `VOID`; all raw runs retained append-only).

## 4. Frozen Decision Rules (Strict C2)

- **Rule 0 (Exactness):** `0` failures across all finite mathematical checks, Rust unit/property tests (periodic, multicycle, fixed-point, marked-row), `150/150` real blocks, and `24/24` guard blocks.
- **Rule A (Constructor Speedup vs `#2257`):** At least one transport variant achieves `<= 0.10x` (`>= 10x` faster) constructor CPU time vs `ref_2257_bwt` with zero repeat overlap on all 4 corpora while retaining `>= 80%` of `#2257`'s visit reduction.
- **Rule B (Paid Dense-Corpus Break-Even):** At least one transport variant beats matched online `ctrl_fl_online_4lane` in **total paid `C + E`** (`<= 0.95x` median thread CPU time, zero repeat overlap in `VALID` cells) across `docs_md`, `src_rs`, and `repo_json` in both baseline and native builds, WARM and COLD_64M. Direct paid comparison against production `ctrl_mibz2_segmented` is reported alongside.
- **Rule C (Open-Regime Crossover & Band-Native Falsifier):** On `116` held-out `wikidata` Open blocks, verify whether `v4_weiner_runspace` beats row-space adjoint construction on `C`, and report honest paid `C + E` and memory vs `ctrl_fl_online_4lane` and `ctrl_mibz2_open` for both `UnifiedTagFl16` and `v5_band_native`.
- **Rule D (Guards):** Exactness passes `24/24`; report paid `C + E` ratio vs `ctrl_fl_online_4lane` and `ctrl_mibz2_segmented` on `guard_random`, `guard_runs`, and `guard_periodic`, preserving any regression honestly.

## 5. Finite Effort Budget

Single bounded session (`<= 4` active hours), local VM compute only, zero workstation queue runs, zero spending, zero edits outside `research/permutation-constructor-probes/transport-geometry/`, `frontier/atlas/constructors/`, and `frontier/deltas/`.
