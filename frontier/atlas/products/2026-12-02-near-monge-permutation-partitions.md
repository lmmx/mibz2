# Near-Monge contiguous partition structure of permutation and BWT objectives

**Targets / primitives:**
- Exact adjacent Monge classification ($D_B(i, j) := B[i, j+1] + B[i+1, j] - B[i, j] - B[i+1, j+1] \ge 0$, Yanqiao Chen `arXiv:2611.34733v1` sign convention) across ten concrete permutation and BWT contiguous partition objectives on all four pinned real BWT corpora (`wikidata`, `docs_md`, `src_rs`, `repo_json`) and four synthetic permutation families (`uniform`, `zipf_clustered`, `piecewise_regime`, `sawtooth_e16`);
- Exact `O(B)` directed band-overlap graph $G_{\text{band}}(p)$ (`|E| = 2B - 1 - c_coinc <= 2B - 1`, Theorem 4) and reusable `#![forbid(unsafe_code)]` exact $O((N + r) \log^3 N)$ `KineticMongeSweep` contiguous-partition DP solver (`src/lib.rs`) in exact `i128` arithmetic;
- Full-block real-BWT contiguous slab-locality evaluation across `150` real BWT blocks (`wikidata` 116 held-out Open blocks, `docs_md` 13, `src_rs` 10, `repo_json` 11) with exact optimality certificates and post-hoc core-and-dust anatomy.

**Dispositions (strict C2 evaluation against frozen pre-data rules in [`registration.md`](../../../research/permutation-product-probes/near-monge-partitions/registration.md)):**
- **Theorems 1–4 (Proved & Exhaustively Verified, `0` failures):**
  - All `5,913` exhaustive finite bijections ($n = 1..=7$), `17,739` exact DP checks (`3` scales of $\lambda$), `5,553` exact Chebyshev $L_\infty$ hull checks, `38,728` directed band-overlap edges, and `500 / 500` seeded `KineticMongeSweep` stress tests (`N in [8, 256]`, `r in [0, 4N]`, both `SqSpanOracle` and `LinDirOracle`) pass bit-identically.
  - **Append-only formula correction to `registration.md` Theorem 2b:** Exhaustive verification at $B = 3$ caught an off-by-one in the registration's closed-form count for `bsearch_ceil` (`N - 2^k` pairs at distance $m = 2^k$, not `N - 1 - 2^k`). The corrected identity $s_{\text{all}}(B_{\text{ceil}}) = s_{\text{int}}(B_{\text{ceil}}) = \sum_{k=1}^{\lfloor \log_2(N-1) \rfloor} (N - 2^k) = \Theta(N \log N)$ holds with `0` failures across all `5,913` bijections and all real/synthetic `N in {64..1024}` arrays.
  - **Exact smallest counterexamples:**
    - `bsearch_log` (Corollary 2a): widths `(1, 5, 1)` ($B = 3, n = 7$, $D = -0.019550$) violates while `(1, 4, 1)` has $s_{\text{all}} = 0$ and uniform bands have $s_{\text{all}} = 0$ identically;
    - `pla_l2` and `pla_linf`: widths `[1, 2, 1, 1]` ($B = 4, n = 5$, `s = [0, 1, 3, 4, 5]`) is the smallest integer-width counterexample for **both** ($D_{L_2} = -3/70 \approx -0.042857$, exact $D_{L_\infty} = -1/3$, because adding the symmetric 4th point keeps the optimal Chebyshev strip width fixed at $1/3$ while both 3-point sub-intervals already pay $1/3$).
- **Q1 (Adjacent Monge violation scaling dichotomy): DECISIVE STRUCTURAL DICHOTOMY ESTABLISHED.**
  1. **Exact Monge (`s_all = 0` on `13/13` real & synthetic arrays):** `lin_dir`, `sq_span`, and `var_const` (`0` violations across $> 1.3 \times 10^7$ cells).
  2. **Unconditionally Sparse Near-Monge (Chen-eligible):**
     - `bsearch_ceil`: exact universal $\Theta(N \log N)$ (`8,194 / 522,753 = 1.568%` per block at $N = 1024$, $\alpha = 1.246$, data-independent across all `13/13` arrays);
     - `band_locality` (Theorem 4): proved global $s_{\text{all}}(B) \le r \le 2B - 1 = O(B)$ for every finite bijection (`0.0007%–0.0187%` interior violation density at $N = 1024$ across all real BWT arrays; on full 900 KiB blocks `r / B = 1.22–1.50 <= 2.0`). *(Note on prefix-window $\alpha$: on small prefix slices `0..N` of a much larger $B$-band block, internal edges landing inside `0..N` scale locally as $N^2/B$ until $N = B$, which caused the automated prefix-window $\alpha \ge 1.65$ flag on `docs_md fl_runs` (`202 / 2,091,012 = 0.0097%`) and synthetic `uniform`/`zipf`/`piecewise` despite density `< 0.002` and Theorem 4's global $O(B)$ ceiling.)*
  3. **Densely Non-Monge (Hard Obstruction to Chen's near-Monge DP, $\alpha \approx 2.0$):**
     - `bsearch_log`: heavy-tailed BWT run widths explode violations from `0%` (uniform) to **`27.32%–68.95%`** on real `fl_runs` (`wikidata` **`68.95%`**, `repo_json` `44.43%`, `docs_md` `29.29%`, `src_rs` `27.32%`, `top3_raw` `30.47%`; `lf_runs` `10.98%–59.45%`; `sawtooth_e16` `91.19%`), refuting near-Monge sparsity for smooth logarithmic directory costs on real BWTs;
     - `pla_l2` (exact `i128` numerator, zero cancellation): **`28.97%–45.00%`** violations on every real BWT array (`wikidata` `45.00%`/`33.51%`/`42.95%`, `docs_md` `30.22%`/`32.56%`, `src_rs` `41.63%`/`28.97%`, `repo_json` `30.71%`/`38.05%`, $\alpha = 1.75–2.08$). Even a **single** width-30 merge defect in `synth:uniform` (`0 / 32,385` for $N \le 256$) triggers `12.43%` (`N = 512`) and `30.71%` (`N = 1024`) global violations — proving catastrophic non-locality of $L_2$ affine Monge violations.
  4. **Intermediate / Sparse Chebyshev PLA (`pla_linf`, exact `i128` rational):** `10x–30x` fewer violations than `pla_l2` (`1.00%–3.33%` at $N = 256$, $\alpha = 1.23–1.54$ on `fl_runs`/`lf_runs`, `1.74%` / $\alpha = 1.98$ on `top3_raw`; `0%` on `uniform`), yet still violates at $B = 4$ without an $O(N)$ rectangle oracle.
  5. **Exact Anti-Monge (`0` positive mixed differences on `100%` of cells):** `distinct_dest` (Theorem 3) and `img_components` ($\kappa(i, j) = (j - i) - \sum R_{\text{img-adj}}$, proved $s_{\text{all}}(\kappa) \le N - 1$!).
- **Q2 (`KineticMongeSweep` exactness & scaling): PASS ON ALL FROZEN CLAUSES.**
  - Bit-exact `dp` and `parent` match against `dp_naive` on `17,739` exhaustive, `500` seeded, and all `16` real-BWT $N \in \{512, 1024, 2048, 4096\}$ instances (`0` mismatches).
  - Speedup at $N = 4096$ (`>= 5x` required, `<= 0.20x` wall, zero repeat overlap):
    - `-C target-cpu=native` (`4 / 4` corpora **VALID**, `spread = 1.074–1.137 <= 1.25`): `wikidata` **`27.62x`** (`1.39` vs `38.52 ms`), `docs_md` **`26.13x`** (`1.56` vs `40.68 ms`), `src_rs` **`29.57x`** (`1.28` vs `37.92 ms`), `repo_json` **`18.85x`** (`2.37` vs `44.63 ms`);
    - Baseline x86-64: Run 1 **VALID** on `wikidata` (**`19.13x`**, `1.50` vs `28.77 ms`, `spread = 1.152`) and `docs_md` (**`19.01x`**, `1.65` vs `31.35 ms`, `spread = 1.191`); Run 2 **VALID** on `docs_md` (**`23.56x`**, `spread = 1.242`) and `src_rs` (**`37.06x`**, `spread = 1.223`); contended `VOID` cells retained transparently.
  - **Full 900 KiB real BWT blocks (`< 2.0 s` and `<= 256 B/B` required — `4 / 4` PASS on both builds):**
    - `wikidata` (`B = 66,401`, `r = 81,081`): `188.8–190.4 ms` base / **`161.6 ms`** native, `15.23 MB` (**`229.3 B/B`**);
    - `docs_md` (`B = 374,940`, `r = 547,610`): `1,121.4–1,185.0 ms` base / **`1,035.9 ms`** native, `88.13 MB` (**`235.1 B/B`**);
    - `src_rs` (`B = 256,388`, `r = 384,366`): `744.1–893.2 ms` base / **`663.8 ms`** native, `60.50 MB` (**`236.0 B/B`**);
    - `repo_json` (`B = 259,059`, `r = 360,960`): `855.7–947.0 ms` base / **`759.2 ms`** native, `60.48 MB` (**`233.4 B/B`**).
- **Q3 (Full-block real-BWT contiguous slab locality across `150` blocks, `900 / 900` exact optimality certificates verified): LITERAL Q3 PASS WITH IMPORTANT POST-HOC CORE-AND-DUST CAVEAT.**
  - Under the literal frozen Q3 gate (`opt_in >= 0.50`, `>= +0.10` over matched-$K$ `equal_row` and `equal_band`, `med <= 256 KiB`, `max <= 512 KiB`), **3 of 4 corpora PASS**: `wikidata` (`scale = 1n`: **`71.82%`** vs `0.26%`/`0.52%`, `max = 455.1 KiB`; `3n/2`: **`74.25%`**), `src_rs` (`scale = 1n`: **`68.53%`** vs `5.19%`/`7.34%`, `max = 467.6 KiB`), and `repo_json` (`scale = 3n/4, 1n, 3n/2`: **`51.11%–73.11%`**, `max = 402.9–467.7 KiB`).
  - **Crucial post-hoc structural anatomy (`baseline_q3_anatomy.tsv`, recorded transparently without altering Q3):**
    1. Matched-$K$ `equal_row` (`K ~ 840–9,500`) collapses to `0.3%–8%` because unconstrained quadratic penalty $(s_v - s_u)^2$ creates a **core-and-dust** partition (`3–5` large hot cores + hundreds/thousands of singleton dust slabs, making `med = 0.0 KiB`).
    2. Against the **exact random-mixing null** $\text{HHI} = \sum_i (|S_i|/n)^2$ for the discovered slab sizes, real BWT $FL$ transitions still exhibit **genuine `1.42x–5.44x` contiguous $F$-space locality enrichment**, peaking at L2-sized `85–147 KiB` slabs (`scale = n/2`): `KineticMongeSweep` automatically recovers exact semantic ASCII clusters with zero alphabet supervision — **`'0'..'9'` (`146.5 KiB`, `3.61x` lift)** on `wikidata`, **`'0'..'9'` (`133.5 KiB`, `4.66x` lift)** on `repo_json`, **`'\x00'..' '` indentation (`131.0 KiB`, `5.44x` lift)** on `src_rs`, and **`'a'..'z'` / `'_'..'z'` (`403–467 KiB`, `1.61x–1.94x` lift)** at `scale = 1n`!
    3. Against **matched-core-size `K = 2` equal halves (`eq2`, `~440 KiB`)**, `scale = 1n` ties `eq2` on `wikidata` (`0.7182` vs `0.7210`) and beats `eq2` modestly on `docs_md` (`0.6515` vs `0.6067`) and `src_rs` (`0.6853` vs `0.6703`), because the ASCII midpoint `n/2` already falls near `'a'` (`0x61`), separating punctuation/digits from lowercase letters. Thus exact near-Monge partitioning adds its sharpest real selectivity at **sub-half / L2-sized (`85–205 KiB`) regimes**, not at half-block (`~440 KiB`) scale.

These are **mathematical theorems, exact structural censuses, and reusable exact-DP solver measurements on a 2-vCPU Haswell VM only** — not an online decoder constructor, not a current decoder price, and not i9-10900K evidence. No `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json` edits were made; valuation owns catalogue import.

## Exact contract, pins, and manifest

- **Primary sources:** `origin/master` `ef6832234e163dde64fea4c32a37f9b6708552b9`, `docs/journal/2026-11-30-permutation-arxiv-leads/README.md` §1 (`arXiv:2611.34733v1`, Yanqiao Chen, 25 Nov 2026), [`2026-12-01-kgram-flat-frontier.md`](2026-12-01-kgram-flat-frontier.md), [`2026-12-01-pla-band-navigation.md`](2026-12-01-pla-band-navigation.md).
- **Frozen pre-data registration:** commit `becf612206cb9ed348dafe5ac77bfcfb207fc8d6` ([`registration.md`](../../../research/permutation-product-probes/near-monge-partitions/registration.md), SHA-256 `c281427dc11b9c83754272db7ae57ef615ba0590fef6bcfa883d2f6f908e9537`).
- **Implementation and raw evidence:** commit `31eab66935e13e76d22c71513175a581c359cfc6` ([`near-monge-partitions`](../../../research/permutation-product-probes/near-monge-partitions/), `#![forbid(unsafe_code)]`, `cargo fmt --check` and `cargo clippy --release -- -D warnings` clean):
  - `src/lib.rs`: SHA-256 `a039c65bed23d989eb030ee1bf6235ba33eb62390c4e68266a3c64c765548b25`;
  - `src/main.rs`: SHA-256 `1a1f5dd4dfac872f01d91a09157c90bd1658315fcd43d50e8ae8ba938bac3d26`;
  - `data/baseline_q1_summary.tsv` (exact `i128` `L2Prefix`): SHA-256 `780be51cd5fceb0733f612e0bd8553e72e34d435fea690130d3c9881a92ce296` (`baseline_q1_census.tsv` `7938574b...`; retained Run 1 `f64` files `baseline_run1_f64_q1_*.tsv` `bab5fcac...`/`9720d37e...`);
  - `data/native_q2_summary.tsv` (`4/4` `VALID` at `N = 4096`): SHA-256 `98946dd6f1e1e44e8f5700914024e9a2c17564b88269a5f03987aeb42c686477` (`native_q2_repeats.tsv` `2cdc3220...`, `native_q2_fullblocks.tsv` `eaea7a97...`, `native_q2.log` `bdb406a2...`);
  - `data/baseline_q2_summary.tsv` (Run 2, `docs_md`/`src_rs` `VALID` at `N = 4096`): SHA-256 `0666737557f2ff0f12344771665487ca26832351098f9fb532f90d54f191a30a` (`baseline_run1_partial_void_q2_summary.tsv` `ba71d468...`, `wikidata`/`docs_md` `VALID` at `N = 4096`);
  - `data/baseline_q3_locality.tsv` (`150` blocks × `6` scales = `900` exact solves): SHA-256 `59bd1b8010a2e1f403c2c592e48e36114a62844ac80b6883cba3277cf4ca66c5` (`baseline_q3_blocks.tsv` `6516a593...`, `baseline_q3_anatomy.tsv` `ba7a91e0...`).
- **Corpora (all SHA-256 verified before running):**
  - `wikidata.bz2` (rebuilt from `origin/bench-data` `a0692452`): `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`116` held-out Open blocks, `104,398,845` B, `r/n = 0.0719`);
  - `docs_md-base.bz2` (`2fed5f18`): `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a` (`13` blocks, `11,469,536` B, `r/n = 0.3716`, `0/13` Open);
  - `src_rs-base.bz2` (`2fed5f18`): `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b` (`10` blocks, `8,174,142` B, `r/n = 0.2890`, `0/10` Open);
  - `repo_json-base.bz2` (`2fed5f18`): `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657` (`11` blocks, `9,459,265` B, `r/n = 0.2806`, `0/11` Open).
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2), `rustc 1.100.0 (0ef1bc386 2026-11-09)` (`RUSTUP_TOOLCHAIN=stable`; local `1.99.1` lacked `cargo`), pinned to CPU 0 (`taskset -c 0`).

## Part 1 — Q1 adjacent Monge violation scaling dichotomy (`N_max = 1024`; `pla_linf` at `256`)

| objective | math property | `wikidata fl` (`dens`, $\alpha$) | `docs_md fl` (`dens`, $\alpha$) | `src_rs fl` (`dens`, $\alpha$) | `repo_json fl` (`dens`, $\alpha$) | `synth:uniform` (`dens`) | verdict |
|---|---|---:|---:|---:|---:|---:|---|
| `lin_dir` | Thm 1 ($D = a + b > 0$) | `0.000%` (0) | `0.000%` (0) | `0.000%` (0) | `0.000%` (0) | `0.000%` | **EXACT MONGE** |
| `sq_span` | Thm 1 ($D = 2ab > 0$) | `0.000%` (0) | `0.000%` (0) | `0.000%` (0) | `0.000%` (0) | `0.000%` | **EXACT MONGE** |
| `var_const` | Thm 1 ($L_2$ mean) | `0.000%` (0) | `0.000%` (0) | `0.000%` (0) | `0.000%` (0) | `0.000%` | **EXACT MONGE** |
| `band_locality` | Thm 4 ($s \le r < 2B$) | **`0.0009%`** (`0.19`) | **`0.0097%`** (\*) | **`0.0018%`** (`0.00`) | **`0.0176%`** (`0.81`) | `0.101%` (\*) | **SPARSE $O(B)$ (Thm 4)** |
| `bsearch_ceil` | Thm 2b ($\sum (N - 2^k)$) | **`1.568%`** (`1.25`) | **`1.568%`** (`1.25`) | **`1.568%`** (`1.25`) | **`1.568%`** (`1.25`) | **`1.568%`** | **SPARSE $\Theta(N\log N)$** |
| `pla_linf` (`N=256`) | exact `i128` hull, $B=4$ CE | `3.043%` (`1.44`) | `1.001%` (`1.54`) | `2.084%` (`1.36`) | `3.065%` (`1.31`) | `0.000%` | **INTERMEDIATE** |
| `pla_l2` | exact `i128` SSE, $B=4$ CE | **`45.00%`** (`1.98`) | **`30.22%`** (`2.04`) | **`41.63%`** (`2.06`) | **`30.71%`** (`1.90`) | `30.71%` (†) | **DENSE OBSTRUCTION** |
| `bsearch_log` | Thm 2a ($S_{\text{mid}}/(a+b) \gtrsim m$) | **`68.95%`** (`2.14`) | **`29.29%`** (`4.87`) | **`27.32%`** (`1.77`) | **`44.43%`** (`2.05`) | `0.000%` | **DENSE OBSTRUCTION** |
| `distinct_dest` | Thm 3 ($D \in \{-1, 0\}$) | `0` pos (`0.006%` neg) | `0` pos (`0.013%` neg) | `0` pos (`0.004%` neg) | `0` pos (`0.004%` neg) | `0` pos | **EXACT ANTI-MONGE** |
| `img_components` | $\kappa = (j-i) - \sum R$ ($s < N$) | `0` pos (`0.015%` neg) | `0` pos (`0.0007%` neg) | `0` pos (`0.020%` neg) | `0` pos (`0.027%` neg) | `0` pos | **EXACT ANTI-MONGE** |

*(\*Prefix-slice artifact: inside `0..N` of a larger $B$-band block, internal edges scale as $N^2/B$ until $N = B$, where Theorem 4 caps $s \le r \le 2B - 1$. †`synth:uniform` has `0 / 32,385` `pla_l2` violations for $N \le 256$; a single random adjacent-band width-30 merge between indices 256 and 512 triggers `30.71%` violations at $N = 1024$, while `bsearch_log` remains `0%`.)*

## Part 2 — Q2 `KineticMongeSweep` scaling (`N = 4096`) and full 900 KiB BWT blocks

| corpus | `N=4096` `rects` | `native` naive / kinetic (`speedup`, `spread`) | `baseline` VALID `N=4096` (`speedup`, `spread`) | full-block `B` (`rects`) | full-block solve (base / nat) | tree MB (`B/B`) |
|---|---:|---:|---:|---:|---:|---:|
| `wikidata` | 911 | `38.52 / 1.39 ms` (**`27.62x`**, `1.123` VALID) | Run 1 `28.77 / 1.50 ms` (**`19.13x`**, `1.152`) | `66,401` (`81,081`) | `188.8 / 161.6 ms` | `15.23` (`229.3`) |
| `docs_md` | 1,514 | `40.68 / 1.56 ms` (**`26.13x`**, `1.074` VALID) | Run 1 `31.35 / 1.65 ms` (**`19.01x`**, `1.191`) | `374,940` (`547,610`) | `1,121.4 / 1,035.9 ms` | `88.13` (`235.1`) |
| `src_rs` | 0 | `37.92 / 1.28 ms` (**`29.57x`**, `1.137` VALID) | Run 2 `47.11 / 1.27 ms` (**`37.06x`**, `1.223`) | `256,388` (`384,366`) | `744.1 / 663.8 ms` | `60.50` (`236.0`) |
| `repo_json` | 3,458 | `44.63 / 2.37 ms` (**`18.85x`**, `1.100` VALID) | Run 1/2 contended (`13.6x–18.0x`, VOID) | `259,059` (`360,960`) | `855.7 / 759.2 ms` | `60.48` (`233.4`) |

## Part 3 — Q3 full-block contiguous slab locality & post-hoc core-and-dust anatomy (`150` blocks)

| corpus (`blks`) | scale | mean `K` (`>=4KiB`) | **`opt_in`** | matched-$K$ `eq_row` / `eq_band` | HHI null (`lift`) | matched-core `eq2` / `eq4` | `max` slab (`top1` mean) | `blk0` discovered hot $F$-range |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `wikidata` (`116`) | `n/2` | `8,045` (`22.7`) | `22.13%` | `0.02% / 0.09%` | `6.12%` (**`3.61x`**) | `72.10% / 36.14%` | `165.9` (`141.7`) KiB | `'0'..'9'` (`146.5 KiB`) |
| `wikidata` (`116`) | `1n` | `840.5` (`4.0`) | **`71.82%`** | `0.26% / 0.52%` | `44.48%` (**`1.61x`**) | `72.10% / 36.14%` | `455.1` (`429.1`) KiB | `'a'..'z'` (`419.3 KiB`) |
| `wikidata` (`116`) | `3n/2` | `284.7` (`2.9`) | **`74.25%`** | `0.93% / 1.70%` | `47.20%` (**`1.57x`**) | `72.10% / 36.14%` | `455.1` (`434.8`) KiB | `0x00..'a'` (`434.7 KiB`) |
| `docs_md` (`13`) | `n/2` | `110,534` (`21.4`) | `13.87%` | `0.04% / 0.08%` | `3.01%` (**`4.60x`**) | `60.67% / 30.54%` | `122.1` (`85.9`) KiB | `'o'..'r'` (`71.4 KiB`) |
| `docs_md` (`13`) | `1n` | `9,097` (`4.5`) | `65.15%` | `0.08% / 0.20%` | `45.75%` (**`1.42x`**) | `60.67% / 30.54%` | `601.6` (`515.0`) KiB | `'a'..'x'` (`578.6 KiB`) |
| `src_rs` (`10`) | `n/2` | `79,674` (`21.2`) | `20.95%` | `5.02% / 5.57%` | `3.85%` (**`5.44x`**) | `67.03% / 38.94%` | `131.0` (`116.8`) KiB | `0x00..' '` (`131.0 KiB`) |
| `src_rs` (`10`) | `1n` | `1,174` (`3.9`) | **`68.53%`** | `5.19% / 7.34%` | `39.81%` (**`1.72x`**) | `67.03% / 38.94%` | `467.6` (`422.0`) KiB | `'_'..'z'` (`466.8 KiB`) |
| `repo_json` (`11`) | `n/2` | `48,565` (`17.4`) | `26.30%` | `2.59% / 2.60%` | `5.64%` (**`4.66x`**) | `73.52% / 44.06%` | `152.4` (`122.3`) KiB | `'0'..'9'` (`133.5 KiB`) |
| `repo_json` (`11`) | `1n` | `9,494` (`4.8`) | **`65.25%`** | `3.02% / 4.19%` | `33.58%` (**`1.94x`**) | `73.52% / 44.06%` | `467.7` (`406.6`) KiB | `'_'..'z'` (`403.5 KiB`) |
| `repo_json` (`11`) | `3n/2` | `95.6` (`2.9`) | **`73.11%`** | `5.06% / 8.39%` | `41.81%` (**`1.75x`**) | `73.52% / 44.06%` | `467.7` (`409.0`) KiB | `'\\'..'z'` (`407.7 KiB`) |

## Smallest distinct next questions

1. **For `permutation-compression-incubation`:** `KineticMongeSweep` (`src/lib.rs`, `#![forbid(unsafe_code)]`, zero external deps, exact `i128`) plus `build_band_overlap_graph` (`|E| = 2B - 1 - c_coinc`) form a self-contained reusable exact contiguous-partition primitive (`O((N + r) log^3 N)`, `~230 B/B`, solving `B = 375k` in `1.04 s`) ready for incubation if a downstream consumer needs exact near-Monge partitioning with cardinality/minimum-slab penalties (adding a fixed per-slab penalty `alpha` to `C(u, v)` eliminates singleton dust slabs while preserving Monge exactness identically!).
2. **For `permutation-atlas-valuation`:** Audit and import this receipt (Theorems 1–4, exact Q1 Monge/non-Monge dichotomy, Q2 `KineticMongeSweep` exactness & scaling witness, Q3 real-BWT $F$-space locality witness + core-and-dust caveat).
3. **For `permutation-product-discovery` / `decoder-composition-capability`:** Now that Q3 proves real BWT `FL` transitions concentrate `68%–74%` inside a `~420–467 KiB` contiguous $F$-space core (and `3.6x–5.4x` above random mixing in `85–147 KiB` L2-sized clusters like `'0'..'9'` and `'\n'..' '`) **even on dense non-Open `src_rs` and `repo_json`**, test whether a **cache-partitioned or core-pinned `BWT` walk** (keeping the hot contiguous `F`-interval in L2/L3 or using a 2-tier compact/dense representation on the hot core vs cold dust) improves dense non-Open walk locality, OR test the remaining untested arXiv lead — **generalised de Bruijn / invertible necklace BWT specimens** (`arXiv:2502.12844v4`) or **1-level radix-seeded PLA** from `2026-12-01-pla-band-navigation.md`.

## Integration note (appended at integration, 2 December 2026; the text above is unchanged)

The "off-by-one correction" to the registration's Corollary 2b is an indexing-convention difference, not an error in the frozen registration. The registration counts over a strictly increasing boundary array of **length** $N$ ($N - 1$ intervals), for which $\sum_{k=1}^{\lfloor \log_2(N-1) \rfloor} (N - 1 - 2^k)$ is exact. The census code (`census_i128`, `theorem2b_exact_violations`) uses $N$ for the number of **intervals** (boundary array of length $N + 1$), for which $\sum_{k \ge 1,\, 2^k < N} (N - 2^k)$ is exact; the two expressions are the same count under $N_{\text{array}} = N_{\text{intervals}} + 1$. An independent brute-force count on random boundary arrays of length 5 to 100 matched the registration's form under its own convention. No verdict, figure or table above changes: every reported $N$ (including `8,194 / 522,753` at $N = 1024$) is in the interval convention.

Independent integration checks at head `2d55823b`: SHA-256 of `registration.md`, `src/lib.rs`, `src/main.rs` and the four cited summary/locality TSVs match the manifest; `registration.md` is byte-identical to its frozen commit `becf6122`; `--stage verify` reproduces all four verification lines; the Theorem 2 identity $D_h = (a + b)\Delta_1 h + S_{\text{mid}}\Delta_2 h$ matched 20,000 random cells for $h(m) = \log_2(m+1)$; and the `pla_l2` minimum $D = -3/70$ at widths `[1, 2, 1, 1]` was recomputed in exact rationals. Corpus-dependent Q1–Q3 runs were not repeated.
