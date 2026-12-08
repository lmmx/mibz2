# Registration: Piecewise-linear exact-corrected (PLA) navigation for permutation affine bands and BWT run boundaries

Frozen on 1 December 2026 on `origin/master` `1331a75f7be66033c9abbcbf79f178c88dccf7f0` before any implementation, corpus build, or timing measurement. Claim: `permutation-product-discovery`.

## Primary sources and unanswered mathematical questions

Two prior artifacts motivate this investigation:

1. `frontier/atlas/products/2026-12-01-kgram-flat-frontier.md` (#2109) completed the single-interval `k`-gram return-map map across `k in {1, 2, 3, 4}` and four corpora (`wikidata`, `docs_md`, `src_rs`, `repo_json`), proving that single-interval `k`-gram maps fail the non-transcript compactness gates on all `0/12` dense non-Open (`r/n >= 0.21`) cells and pointing to piecewise-linear exact-corrected boundary navigation (`docs/journal/2026-11-30-permutation-arxiv-leads/README.md` §2, citing `arXiv:2611.32049v1` as an unverified hypothesis; note that the paper PDF itself is outside our offline check and we rely solely on proved O'Rourke 1981 / PGM-style optimal $\varepsilon$-PLA mathematics) as a genuinely distinct family on generic finite permutations and real BWT `LF`/`FL` run arrays.
2. `research/permutation-compression/README.md` and `docs/journal/2026-11-30-permutation-research-programme.md` define the generic exact finite-permutation contract: arbitrary multi-cycle bijections $p : [0, n) \to [0, n)$ supporting exact random-access forward $p(x)$ and inverse $p^{-1}(y)$ queries in compact space without transcript hiding. A general $B$-band piecewise-affine bijection (`p(x) = d_j + (x - s_j)` on maximal contiguous affine bands `I_j = [s_j, s_{j+1})`) reduces arbitrary coordinate lookup to exact predecessor queries `pred(S, x) = max { j : s_j <= x }` on the strictly increasing boundary array `0 = s_0 < s_1 < ... < s_{B-1} < n`.

We freeze three proved mathematical claims (verified exhaustively on finite/adversarial suites) and three empirical falsifiers (`Q1`, `Q2`, `Q3`) before seeing any data.

## Mathematical claims to prove and verify exhaustively

1. **Theorem 1 (Band-count symmetry of finite bijections):** For every finite bijection $p : [0, n) \to [0, n)$ ($n \ge 1$), the maximal contiguous affine band counts of $p$ and $p^{-1}$ are identically equal: $B(p) = B(p^{-1})$, and the bands of $p^{-1}$ are the exact images of the bands of $p$ sorted by destination start.
2. **Theorem 2 (Exact worst-case optimal $\varepsilon$-PLA segment bound and tightness):** For every strictly increasing integer sequence $0 = s_0 < s_1 < \dots < s_{B-1} < n$ of length $B \ge 1$ and every integer error bound $\varepsilon \ge 1$, the minimum number $M^*(\varepsilon)$ of contiguous linear segments covering $\{(s_j, j)\}_{j=0}^{B-1}$ within vertical error $\pm \varepsilon$ satisfies
   $$1 \le M^*(\varepsilon) \le \left\lceil \frac{B}{2\varepsilon + 2} \right\rceil.$$
   Moreover, this upper bound is **exact and attained for every $B \ge 1$ and $\varepsilon \ge 1$** by the alternating-width sawtooth bijection with band widths $(L, 1, \dots, 1)$ repeated with period $2\varepsilon + 2$ ($L = (2\varepsilon + 1)^2 + 1$) and bands placed in reversed destination order so every boundary is a genuine cut ($\delta_j \neq \delta_{j-1}$).
3. **Theorem 3 (Exact fixed-point monotone predecessor window):** For every optimal $\varepsilon$-PLA segment $k$ covering band ranks $[a_k, b_k]$, every feasible slope lies in $[0, 1]$ (since $s_{j+1} - s_j \ge 1$). Storing `(key: u32, slope_q32: u32, intercept: i32, hi: u32)` (`16 B/segment`, zero floating-point arithmetic) with certified integer error $|\hat{y}_k(s_j) - j| \le \varepsilon$ on all $j \in [a_k, b_k]$ and monotone clamping $\hat{y}_k(x) \in [0, b_k]$ guarantees that for **every** query $x \in [s_{a_k}, s_{b_k + 1})$, the true predecessor $j = \mathrm{pred}(S, x)$ lies in
   $$j \in \bigl[\max(0, \hat{y}_k(x) - \varepsilon - 1),\; \min(b_k, \hat{y}_k(x) + \varepsilon)\bigr],$$
   a deterministic window of width at most $2\varepsilon + 2$.

## Frozen questions and strict C2 decision rules

### Q1 — Structural compression census of optimal $\varepsilon$-PLA on real BWT run arrays and synthetic permutations

Measure exact $O(B)$ O'Rourke double-hull optimal $\varepsilon$-PLA (exact `i128` cross-products, zero float rounding) for $\varepsilon \in \{4, 8, 16, 32, 64\}$ on:
- **Real BWT `FL` ($F$-order mapped $L$-runs, $B = r$) and `LF` ($L$-runs, $B = r$) band-start arrays** across all four pinned corpora:
  - `wikidata.bz2` held-out `116` primary Open-admitted blocks (`104,398,845` B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, rebuilt from `origin/bench-data`);
  - `docs_md` (`13` dense blocks `>= 1024 B`, `11,469,536` B, `base_bz2_sha256 = ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`, pinned commit `2fed5f184bf66ddaa50c72779a126dafe7811eef`);
  - `src_rs` (`10` dense blocks `>= 1024 B`, `8,174,142` B, `base_bz2_sha256 = dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`, commit `2fed5f18`);
  - `repo_json` (`11` dense blocks `>= 1024 B`, `9,459,265` B, `base_bz2_sha256 = d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`, commit `2fed5f18`);
- **Real `top_3gram` sparse return-band boundary arrays** on held-out `wikidata` (`B_raw` and Nishimoto-Tabei `d = 2` `B_bal`);
- **Synthetic generic $B$-band bijections** (`n = 900,000`, `B = 60,000` and `B = 250,000`): `uniform_bands`, `zipf_clustered`, `piecewise_regime` (8 constant-density regimes), and `adversarial_sawtooth` (Theorem 2 extremal bijection).

**Frozen Q1 PASS criterion:** At $\varepsilon = 16$, optimal recursive PLA on real BWT `FL` or `LF` band arrays achieves **both** (a) aggregate segment compression $B / M^*(16) \ge 100\times$ (at least $2.94\times$ above the Theorem 2 worst-case floor $2\varepsilon + 2 = 34$) **and** (b) median per-block total PLA index size (all recursive levels, `16 B/seg`) $\le 32\text{ KiB}$ (L1d-resident) on at least one of the dense non-Open corpora (`docs_md`, `src_rs`, `repo_json`) or held-out `wikidata`. Failure on all four real BWT corpora records a **SCOPED STRUCTURAL OBSTRUCTION**.

### Q2 — Generic $B$-band bijection random-access consumer benchmark (`p(x)` queries)

Evaluate exact random-access forward queries `p(x)` (deterministic xorshift64* sequence of `200,000` queries/block, verified exact by bit-exact XOR+wrapping-add checksum against `explicit_u32` on every block before timing) on real `FL` $B$-band bijections (`wikidata`, `docs_md`, `src_rs`, `repo_json`) and synthetic `uniform_bands`, `zipf_clustered`, `piecewise_regime` (`n = 900,000`, `B = 60,000`, `2,000,000` queries each).

**Matched prebuilt arms (`#![forbid(unsafe_code)]`, every byte charged):**
1. `explicit_u32`: `4 * n` B (speed floor / space ceiling, `0` search);
2. `bsearch_std`: `8 * B` B (`s: Vec<u32>`, `d: Vec<u32>`, `partition_point`);
3. `eytzinger`: `8 * B` B (1-indexed BFS Eytzinger layout of `s` + aligned `d`, branchless loop);
4. `uniform_dir_matched`: `8 * B` + uniform shift directory `dir[x >> shift]` with largest `shift` whose directory bytes are `<=` the block's `pla_eps16` index bytes (fair matched-memory baseline; `shift` clamped so `dir` has at least 2 entries) + binary search inside `[dir[b], dir[b+1])`;
5. `uniform_dir_s6`: `8 * B` + `dir[x >> 6]` (`4 * ((n >> 6) + 2)` B ≈ `56 KiB/blk`) + binary search inside bucket;
6. `pla_eps8`: `8 * B` + optimal recursive $\varepsilon = 8$ PLA (`16 B/seg`, top levels at $\varepsilon_{\text{top}} = 8$ until root `<= 16` segs) + exact local window search (`<= 18` entries);
7. `pla_eps16`: `8 * B` + optimal recursive $\varepsilon = 16$ PLA (`16 B/seg`) + exact local window search (`<= 34` entries);
8. `pla_eps32`: `8 * B` + optimal recursive $\varepsilon = 32$ PLA (`16 B/seg`) + exact local window search (`<= 66` entries).

**Frozen Q2 PASS criterion:** At least one `pla_eps*` arm beats **all three** $O(B)$-space controls (`bsearch_std`, `eytzinger`, and `uniform_dir_matched`) by $\ge 10\%$ ($\le 0.90\times$ median wall time with zero `min..max` repeat overlap) in **both** warm and 64 MiB L3-cold modes across **both** baseline x86-64 and `-C target-cpu=native` on held-out `wikidata` or on at least `2 / 3` dense non-Open corpora (`docs_md`, `src_rs`, `repo_json`), while maintaining `total_B < 4 * n`.

### Q3 — Full-block BWT orbit walk (`FL` exact decompression) on `Open` and dense non-`Open` corpora

Compare exact full-block BWT orbit emission (verified 100% byte-identical to `mibz2::bwt::walk` with `0xA5` poison prefill on every block across all 4 corpora):
1. `ctrl_dense_bwt_walk`: shipped `mibz2::bwt::walk` (`4 * n` B);
2. `move_d2_fl`: Nishimoto-Tabei `d = 2` balanced `FL` move structure (`16 * (B_bal + 1)` B, `<= 4` fast-forward steps/byte, zero predecessor search);
3. `pla_eps16_fl`: optimal recursive $\varepsilon = 16$ PLA on un-inflated `FL` bands (`9 * B + 16 * M_total` B: `s: Vec<u32>`, `d: Vec<u32>`, `sym: Vec<u8>`, recursive `PlaSeg` levels);
4. `uniform_dir_s6_fl`: uniform shift directory `dir[x >> 6]` on un-inflated `FL` bands (`9 * B + 4 * ((n >> 6) + 2)` B).

**Frozen Q3 PASS criterion:** `pla_eps16_fl` beats **both** `move_d2_fl` and `ctrl_dense_bwt_walk` by $\ge 10\%$ ($\le 0.90\times$ median wall time, zero repeat overlap) in both warm and cold modes on both baseline x86-64 and `-C target-cpu=native` on at least one real corpus while maintaining `total_B < 4 * n`.

## Exactness, measurement protocol, and validity gates

- **Standalone probe crate:** `research/permutation-product-probes/pla-band-navigation/` (`#![forbid(unsafe_code)]`, public `mibz2` API only, `cargo fmt --check` and `cargo clippy -- -D warnings` clean; zero edits to `src/`, root `Cargo.*`, `bench/`, or `frontier/atlas/catalog.json`; zero workstation runs).
- **Exhaustive finite & synthetic verification before any timing:**
  1. Exhaustive verification of Theorems 1, 2, and 3 on all $n!$-enumerated permutations for $n \in \{1..=7\}$ ($5,913$ bijections) across $\varepsilon \in \{1, 2, 4\}$ (checking $B(p) = B(p^{-1})$, exact $M^*(\varepsilon)$ against brute-force dynamic-programming optimal $\varepsilon$-PLA on all $5,913$ permutations, Theorem 2 bound, and every single $x \in [0, n)$ exact predecessor and $p(x), p^{-1}(y)$ match);
  2. Constructive verification of Theorem 2 tightness ($M^*(\varepsilon) = \lceil B / (2\varepsilon + 2) \rceil$ exactly, zero quantization splits) across all $\varepsilon \in \{1, 2, 4, 8, 16, 32, 64\}$ and $B \in \{1..=100, 1000, 10000\}$;
  3. Exact verification of all Q2 arms (`p(x)` and `p^{-1}(y)` on all synthetic + real blocks) and all Q3 arms (100% byte-identical to `mibz2::bwt::walk` on all 150 real blocks + synthetic periodic/multicycle/edge cases).
- **Benchmark harness:** Pinned to CPU 0 (`taskset -c 0`), single-threaded, reusable output buffer, 7 interleaved order-reversed repeats in both Warm (in-situ warm-up) and Cold (64 MiB cache-eviction sweep > 45 MiB L3 before each arm pass), compiled for both baseline x86-64 and `-C target-cpu=native`. Per-repeat raw timings archived alongside summaries.
- **Contention validity gate:** A corpus × build run is `VALID` only if the control (`bsearch_std` in Q2, `ctrl_dense_bwt_walk` in Q3) satisfies `max / min <= 1.25` in both warm and cold modes. Any contended `VOID` run is retained transparently on disk and never discarded or relabelled.
- **Honest scope limits:** Prebuilt structural and consumer measurements on the 2-vCPU Haswell VM only; offline build times are reported separately per arm and never conflated with online constructors, current decoder prices, or physical i9-10900K evidence.
