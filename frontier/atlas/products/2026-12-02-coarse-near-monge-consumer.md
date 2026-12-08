# Coarsened near-Monge partitioning, selective BWT consumers, and the shortcut utilization law

**Targets / primitives (`permutation-product-discovery--coarse-near-monge-consumer`, drawing on [`2026-12-02-near-monge-permutation-partitions.md`](2026-12-02-near-monge-permutation-partitions.md) @ `2f59b48b`):**
- **Theorem 5 & Q1 (`PenalizedSqSpanOracle`):** Exact per-slab fixed penalty $\alpha \ge 0$ in `KineticMongeSweep` (`C_{\gamma,\alpha}(u,v) = \gamma(s_v - s_u)^2 + \alpha$), tested for bit-exact optimality and suppression of #2164's core-and-dust fragmentation;
- **Q2 (Direct $O(r + M)$ run-space coarsening vs exact oracle):** Zero-`T`-vector run-space transition-matrix aggregation (`W_{LF}^T == W_{FL}`) driving exact $O(M^2)$ DP over alphabet boundaries (`alpha_dp`), split alphabet buckets (`alpha_split_dp`, max 32 KiB), and uniform row grids (`grid256_dp`, `grid512_dp`), evaluated on the identical row-level `i128` objective against `KineticMongeSweep` and size-matched `eq_row_matchedK` / `eq_64k` controls;
- **Q3 & Theorem 6 (Causal locality-to-consumption & paid trade-off frontier):** Two exact `#![forbid(unsafe_code)]` BWT walk consumers in 1-lane and 4-lane segmented modes (`SlabU16` width-capped `<= 65,535` local-offset + `0xFFFF` escape; `HotCoreLf2` selective 2-step $LF^2$ on a fixed-width contiguous window $H$ with exact matched-width causal controls `opt` max-$p_{\text{stay}}$ vs `mid` vs `low` min-$p_{\text{stay}}$), compared against `ctrl_u32`, `full_lf2`, and shipped `mibz2::bwt::Segmented`, charging discovery + selection + base build + extra build + walk + full working-set bytes on both `base` and `jcc32` builds, WARM and L3-COLD.

**Dispositions (strict C2 evaluation against frozen pre-data rules in [`registration.md`](../../../research/permutation-product-probes/coarse-near-monge-consumer/registration.md), zero threshold relaxation):**
- **Theorem 5 & Q1 (Per-slab penalty suppresses core-and-dust fragmentation): UNANIMOUS PASS (`4 / 4` corpora).**
  - `0` exactness mismatches across `5,913` exhaustive finite bijections ($n = 1..=7$, `17,739` DP checks) and `300 / 300` seeded stress instances ($N \in [8, 128]$, including large $\alpha$ forcing $K \in \{1, 2, 3\}$).
  - At $\alpha = 0.010 \cdot \lambda n$, `1n` scale: median slab count $K$ collapses by **`309x–5,611x`** (`wikidata` `926 -> 3`, `docs_md` `8,665 -> 3`, `src_rs` `1,559 -> 4`, `repo_json` `16,832 -> 3`), median slab span rises from `0.00 KiB` to **`271.2–424.7 KiB`** (`>= 32 KiB`), and exact $L_{\text{in}}$ **rises** to **`100.0%–114.2%`** of $\alpha = 0$ (`0.7439`, `0.6961`, `0.6864`, `0.7273`). At `n/2` scale: `765x–12,557x` $K$ collapse (`med = 81.4–113.0 KiB`, HHI lift `2.00x–2.57x`).
- **Q2 (Run-space coarsening frontier vs exact oracle): MIXED / PARTIAL UNDER LITERAL C2 (`3 / 4` corpora meet `>= 500x` speedup; `4 / 4` pass locality retention, scratch memory, and `wikidata < 1.0 ms/blk`), WITH SURPRISING `grid256_dp` > `alpha_split_dp` FINDING.**
  - `0` mismatches verifying run-space $W_{LF}^T == W_{FL}$ against explicit $FL$ across all `150` real BWT blocks (`450 / 450` matrices).
  - On the 24-block exact-oracle panel at `1n_a0.010` (`schedstat` thread CPU time, zero `T`-vector): `alpha_split_dp` (`M = 96.6–184.0`, `132.8–458.0 KiB <= 1 MiB`) retains **`98.26%–99.56%`** of exact-oracle $L_{\text{in}}$ (`4 / 4 >= 95%`), at **`0.604 ms/blk`** (`< 1.0 ms/blk`, `412.9x`) on `wikidata`, **`3.000 ms/blk`** (`742.4x`) on `docs_md`, **`2.001 ms/blk`** (`582.6x`) on `src_rs`, and **`1.996 ms/blk`** (`666.1x`) on `repo_json` (vs `249.4–2,227.1 ms/blk`, `22.8–86.1 MiB` exact oracle). Literally under C2 (`>= 500x` across all 4 corpora), `alpha_split_dp` misses `500x` on sparse `wikidata` (`412.9x` at `1n_a0.010`, `498.9x` at `n/2_a0.010`) solely because `wikidata`'s low run density (`r/n = 0.072`) makes the exact oracle itself `5x–9x` faster (`249 ms`) than on dense corpora (`1,166–2,227 ms`).
  - **Uniform `grid256_dp` strictly beats `alpha_split_dp` on exact objective gap (`4 / 4` corpora, both scales):** at `1n_a0.010`, `grid256_dp` (`783 KiB`) achieves `+0.46%..+1.75%` objective gap vs `+1.33%..+10.16%` for `alpha_split_dp`; at `n/2_a0.010` on `src_rs`, `grid256_dp` retains `100.4%` (`+32.5%` gap) while `alpha_split_dp` drops to `82.8%` (`+202.5%` gap) because uniform cuts split inside giant ASCII character buckets (`' '`, `'e'`, `'"'`, `'0'`) where distinct context regimes live. Both beat size-matched `eq_row_matchedK` (`K = 2.75–4.0`) by **`+20 to +36 pp`**.
  - **64 KiB `u16` slab-width obstruction (all 150 blocks):** Capping $|S_k| \le 65,535$ collapses in-slab locality from `67.2%–74.0%` down to **`11.40%–20.56%`** (`79.4%–88.6%` escape rate), barely matching or trailing naive `eq_64k` (`9.44%–21.14%`; `src_rs` `20.56%` vs `21.14%`) while multiplying slab count from `K = 12.8–14.0` to `34.6–38.5`.
- **Theorem 6 (Proved & Exhaustively Verified) — Exact Shortcut Utilization Law for Selective 2-Step $LF^2$:**
  - On any single-cycle BWT bijection $LF$ and subset $H \subseteq [0, n)$ of width $W = |H|$, partitioning $H$ into its $m = W(1 - p_{\text{stay}}(H))$ maximal $LF$-orbit runs of lengths $\ell_1, \dots, \ell_m$ yields exact executed 2-step jumps
    $$J(H) = \sum_{i=1}^{m} \left\lceil \frac{\ell_i}{2} \right\rceil = \frac{W + O(H)}{2} \le W\left(1 - \frac{p_{\text{stay}}(H)}{2}\right)$$
    (up to $\pm 1$ if `orig_ptr` or a segment start lands inside a run of $H$), where $O(H)$ is the odd-length run count.
  - Verified with **`0` failures** across all `873` single-cycle bijections ($n = 2..=7$, `23,115` windows) and all `150` real BWT blocks × `3` widths × `3` arms (`max |J_exec - (W + O(H))/2| <= 1`).
  - **Structural consequence (self-cannibalization):** Every in-core transition $x \in H, LF(x) \in H$ skips right past $LF(x)$'s own table entry. On real BWTs (`W = 65,536`), `opt` (`p_stay = 0.363–0.698`) wastes **`27.11%–42.95%`** of its 512 KiB `hot_lf2` table (`57.05%–72.89%` utilization), whereas the causal negative control `low` (`p_stay = 0.000–0.089`) achieves **`95.23%–100.00%`** utilization (at `W = 131,072`: `opt` wastes `31.09%–43.76%` vs `low` `0.07%–7.86%`).
- **Q3a (Causal locality-to-consumption test): CAUSAL NULL / SCOPED OBSTRUCTION (`0 / 4` corpora pass across `base` and `jcc32`, warm & L3-cold).**
  - `hot64_opt` vs matched-width `hot64_low` (`0 / 4` pass `CI upper < 0.98x` across both builds in walk or paid, 1-lane or 4-lane, across `W in {32K, 64K, 128K}`): in 1-lane walk `opt` **never** beats `low`, strictly **regressing by `+9.8%`** on `docs_md` L3-cold `base` (`1.0983 [1.0274, 1.3067]`) and `1.001x–1.056x` across all 4 corpora on `jcc32` warm, while zero-$p_{\text{stay}}$ `hot64_low_1l` achieves the best 1-lane speedup vs `ctrl_u32_1l` (`0.894x–0.982x` `base`, `0.941x–0.997x` `jcc32`), confirming Theorem 6 directly in measured CPU time. The sole single-build `CI upper < 0.98x` cell (`repo_json` `base` warm `paid_hot64_opt_vs_low = 0.9314 [0.8930, 0.9759]`) vanishes under `jcc32` (`1.0011 [0.9542, 1.0301]`).
  - `slab_u16(alpha_split_dp)` vs `slab_u16(eq_64k)` (`0 / 4` pass; **strict regression on all 4 corpora**): DP partitioning is `1.09x–1.16x` slower in 4-lane walk and `1.11x–1.29x` slower in paid total (`base` & `jcc32`, warm & L3-cold) because `K = 35–39` uneven slabs add deeper `slab_base` lookup on `79%–89%` escaped steps plus `4–34 ms` DP selection overhead.
- **Q3b (Prebuilt 4-lane consumer witness vs `ctrl_u32_4l`, `CI upper <= 0.95x` across both builds): FAIL (`0 / 4` corpora).**
  - `slab_u16` regresses `2.38x–3.17x`; all `hotcore_lf2` arms are `0.86x–1.05x` (`base`) / `0.94x–1.03x` (`jcc32`).
  - **Crucial `jcc32` branch-alignment diagnostic:** Enabling `-x86-align-branch-boundary=32` sped up `ctrl_u32_4l` itself by **`1.19x–1.77x`** (`docs_md` `236.1 -> 139.0 ms`, `src_rs` `149.2 -> 91.8 ms`), collapsing `full_lf2_4l`'s apparent `base`-build prebuilt gain (`0.72x–0.93x`) to **`0.961x–1.000x`** under `jcc32` (`0 / 4` pass across both builds).
- **Q3c (Paid total-cost witness vs `paid_ctrl_u32_4l`, `CI upper <= 0.97x` across both builds, peak mem `<= 1.25x`): FAIL (`0 / 4` corpora).**
  - Every coarsened and selective consumer loses on paid total (`paid_slab_u16`: `2.61x–4.06x`, `1.59x` mem; `paid_hot64_opt/low`: `1.04x–1.37x`, `1.12x` mem; `paid_hot64_mid` zero-select: `0.96x–1.04x`; `paid_full_lf2`: `1.04x–1.61x`, `2.58x` mem), while shipped 32-lane prefetched `mibz2::bwt::Segmented` (`paid_prod_segmented`) runs at **`0.26x–0.43x`** across all 4 corpora and both builds (`4 / 4`).

These are **exact mathematical proofs, exhaustive verifications, and 2-vCPU Haswell VM diagnostic measurements only** — not a production decoder change and not i9-10900K evidence. No `src/`, root `Cargo.*`, `bench/`, `frontier/atlas/catalog.json`, or prior receipts were modified.

## Exact contract, pins, and manifest

- **Primary sources:** `origin/master` `2f59b48b0020f68502809790d4c103fb0528069e`, [`2026-12-02-near-monge-permutation-partitions.md`](2026-12-02-near-monge-permutation-partitions.md) (`@2f59b48b`), `research/permutation-product-probes/near-monge-partitions/src/lib.rs` (`@2f59b48b`), and the 2 December 2026 owner direction in `frontier/claims/permutation-product-discovery.toml`.
- **Frozen pre-data registration:** commit `b8c7dbb4d1f8a53a045c0b7c9fd9f6cde7140915` ([`registration.md`](../../../research/permutation-product-probes/coarse-near-monge-consumer/registration.md), SHA-256 `93dd564f765fd399bcf47bcad476637968f6adb923220dc78555422f5e44e003`).
- **Implementation, raw evidence, and structured findings:** commit `1af59709620e7be6d884d1c9a5e1dd84cb898d58` ([`coarse-near-monge-consumer`](../../../research/permutation-product-probes/coarse-near-monge-consumer/), `#![forbid(unsafe_code)]`, `cargo fmt --check` and `cargo clippy --release -- -D warnings` clean):
  - `Cargo.toml`: `274b35b419a55370c5ec6c0ef59e8ddb4c13f3b0e490629931a7d605563523c9`
  - `src/lib.rs`: `1bc62fe5fe67e230ea5d25adc9b3cb89decdce926cc34389d0385483b1c1cb97`
  - `src/consumers.rs`: `19f58ecf2c4e67110e45deb05e504dced4cda5ff8fbf4cac2b8810919c2800e8`
  - `src/main.rs`: `0cf03ff8a5ea033a7aab9a3fe12a8184d0da399983223b34afff516d73de04e5`
  - `data/q1_alpha_sweep.tsv`: `97cde65927f4f57586a4258af5004c6c8c9f938472aa8d916152bcd8a536ce36`
  - `data/q2_coarsening_oracle.tsv`: `911d8e711691681c354c7c13ea7d74fd90823b81c568c9cd7ec523d798632369`
  - `data/q2_coarsening_all150.tsv`: `6ae25229294047d1a6819e3fa2c78b750b960d08e550c04e68a00066afab656f`
  - `data/theorem6_jump_law.tsv`: `69f5e4177b6fd04695a52fdf0e8ba947848bd8f99d0c75c1af2eae9259f2fdde`
  - `data/q3_base_summary.tsv`: `9a1f9377ee8b0d77d18fdb97ff584ce377456de4e920efc9e68ad8c621855765` (`q3_base_repeats.tsv` `2857d9cb...`, `q3_base_frontier.tsv` `902bf60f...`)
  - `data/q3_jcc32_summary.tsv`: `6eddad090ebff728a9da6bf604f61d3b630d5572a3c30636c8b8a6bfe55f2c99` (`q3_jcc32_repeats.tsv` `b0f1a904...`, `q3_jcc32_frontier.tsv` `673eab69...`)
  - `data/environment.txt`: `9f12daa671265f6e214595a1c36999af4b74cda776a3f5ac214dab92c5bf0066`
- **Pinned corpora (all SHA-256 verified before running):**
  - `wikidata.bz2` (`origin/bench-data` `a0692452`, `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): `116` held-out Open blocks (`104,398,845` B; blocks `117..233`);
  - `docs_md-base.bz2` (`2fed5f18`, `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`): `13` blocks (`11,469,536` B);
  - `src_rs-base.bz2` (`2fed5f18`, `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`): `10` blocks (`8,174,142` B);
  - `repo_json-base.bz2` (`2fed5f18`, `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`): `11` blocks (`9,459,265` B).
- **Exactness verification (`--stage verify`, `0` failures):**
  - Theorem 5 exhaustive (`5,913` bijections $n = 1..=7$, `17,739` DP checks) + `300/300` seeded stress ($N \in [8, 128]$);
  - Theorem 6 exhaustive (`873` single-cycle bijections $n = 2..=7$, `23,115` windows) + all `150` real BWT blocks (`max diff <= 1`);
  - Consumer edge cases ($n \in \{0, 1, 2, 3, 7, 16, 65535, 65536, 65537\}$, `0%`/`100%` escape, `20` multi-cycle bijections, `orig_ptr` / segment-start collisions inside `LF^2`) + **all `150` real BWT blocks** bit-identical to `mibz2::bwt::Plain::invert` across every consumer (`ctrl_u32_1l/4l`, `slab_u16_dp/eq64k_1l/4l`, `hotcore_lf2_opt/mid/low_1l/4l`, `full_lf2_4l`) and `450/450` run-space transition matrices bit-identical to explicit $FL$.
- **Hardware, timing & scope notes (transparent):**
  - 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, 32 KiB L1d, 256 KiB L2, 45 MiB L3, AVX2+BMI2), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned CPU 0 (`taskset -c 0`).
  - Under shared-devbox load (`loadavg ~6.8–7.4`), Q2 oracle timings and Q3 timings use safe nanosecond thread CPU time from `/proc/thread-self/schedstat` field 0 (immune to runqueue wait, ~4 ms kernel tick quantization captured inside the 9-repeat paired 96.1% order-statistic CIs `[sorted[1], sorted[7]]`).
  - **Budget-driven scope disclosure for Q3 `wikidata`:** `verify`, `theorem6`, and `q2_coarsening_all150` ran on **all `150` blocks** (all `116` held-out `wikidata` blocks + `13` `docs_md` + `10` `src_rs` + `11` `repo_json`). For Q3 `base` + `jcc32` timing (`9` rotated repeats × `4` cache/mode matrices × `17–12` arms), `docs_md`/`src_rs`/`repo_json` ran on **all** blocks (`13`/`10`/`11`), while `wikidata` used the frozen 12-block stratified held-out panel (`0, 10, ..., 110`) to stay strictly within the 3-hour VM budget.
  - Note on `data/q2_coarsening_all150.tsv`: its `mean_ms_per_blk` column measured wall time around both solving and full-block `eval_row_partition(&blk.fl)` verification; all Q2 solver-only speedups below come from `data/q2_coarsening_oracle.tsv`'s dedicated `schedstat` solver-only loop.
  - Note on `paid` vs `walk` raw medians: in `walk_warm`/`walk_cold`, 10–13 `PrebuiltBlock` structs (~250–300 MiB total across all arms) exceed the 45 MiB L3 so each block's `T` arrives L3-cold; in `paid_warm`/`paid_cold`, each arm builds `scratch_tt` (`3.6 MiB`) immediately before walking it, so `scratch_tt` starts 100% L3-warm (making `paid_ctrl_u32_4l` slightly faster in raw ms than `walk_ctrl_u32_4l`). Every paired ratio compares arms under identical cache conditions within each rotated repeat.

## Part 1 — Q1 Theorem 5 & core-and-dust suppression (`24`-block exact-oracle panel)

| corpus (`blks`) | scale | $\alpha=0$: med $K$ / $L_{\text{in}}$ / med slab | $\alpha=0.010\lambda n$: med $K$ (`reduction`) | $L_{\text{in}}$ (`vs a=0`) | HHI null (`lift`) | med / max slab (KiB) | Q1 rule |
|---|---|---:|---:|---:|---:|---:|---|
| `wikidata` (`12`) | `1n` | `926` / `0.7156` / `0.00 KiB` | **`3`** (`309x`) | **`0.7439`** (`104.0%`) | `0.4737` (`1.57x`) | `424.7 / 450.2` | **PASS** |
| `docs_md` (`4`) | `1n` | `8,665` / `0.6659` / `0.00 KiB` | **`3`** (`2,888x`) | **`0.6961`** (`104.5%`) | `0.5276` (`1.32x`) | `275.7 / 601.6` | **PASS** |
| `src_rs` (`4`) | `1n` | `1,559` / `0.6864` / `0.00 KiB` | **`4`** (`390x`) | **`0.6864`** (`100.0%`) | `0.4004` (`1.71x`) | `271.2 / 466.8` | **PASS** |
| `repo_json` (`4`) | `1n` | `16,832` / `0.6368` / `0.00 KiB` | **`3`** (`5,611x`) | **`0.7273`** (`114.2%`) | `0.4473` (`1.63x`) | `358.6 / 467.7` | **PASS** |
| `wikidata` (`12`) | `n/2` | `6,886` / `0.2218` / `0.00 KiB` | **`9`** (`765x`) | **`0.3464`** (`156.1%`) | `0.1537` (`2.25x`) | `81.4 / 234.7` | **PASS** |
| `docs_md` (`4`) | `n/2` | `125,574` / `0.1277` / `0.00 KiB` | **`10`** (`12,557x`) | **`0.2299`** (`180.1%`) | `0.1150` (`2.00x`) | `81.9 / 161.8` | **PASS** |
| `src_rs` (`4`) | `n/2` | `84,147` / `0.2141` / `0.00 KiB` | **`8`** (`10,518x`) | **`0.3538`** (`165.3%`) | `0.1442` (`2.45x`) | `113.0 / 175.4` | **PASS** |
| `repo_json` (`4`) | `n/2` | `50,316` / `0.2312` / `0.00 KiB` | **`10`** (`5,032x`) | **`0.3537`** (`153.0%`) | `0.1378` (`2.57x`) | `93.5 / 253.9` | **PASS** |

## Part 2 — Q2 direct run-space coarsening vs exact oracle (`1n_a0.010`, plus `n/2_a0.010` contrast)

| corpus | solver | mean $M$ | mean $K$ | $L_{\text{in}}$ (`vs oracle`) | exact `obj_gap` | solve ms/blk (`speedup`) | scratch (KiB) |
|---|---|---:|---:|---:|---:|---:|---:|
| `wikidata` | `oracle_kinetic` (`1n_a0.010`) | `61,765.7` | `3.00` | `0.7439` (`100.0%`) | `0.00%` | `249.39` (`1.0x`) | `22,804.1` |
| `wikidata` | `alpha_split_dp` (`1n_a0.010`) | `96.6` | `3.00` | `0.7407` (**`99.56%`**) | `+1.33%` | **`0.604`** (`412.9x`) | **`132.8`** |
| `wikidata` | `grid256_dp` (`1n_a0.010`) | `256.0` | `3.00` | `0.7431` (**`99.89%`**) | **`+0.46%`** | `0.999` (`249.5x`) | `783.0` |
| `wikidata` | `eq_row_matchedK` (`1n_a0.010`) | `3.0` | `3.00` | `0.3766` (`50.62%`) | `+94.60%` | `0.000` | `0.0` |
| `docs_md` | `oracle_kinetic` (`1n_a0.010`) | `333,203.5` | `3.00` | `0.6961` (`100.0%`) | `0.00%` | `2,227.09` (`1.0x`) | `86,065.3` |
| `docs_md` | `alpha_split_dp` (`1n_a0.010`) | `184.0` | `3.00` | `0.6898` (**`99.09%`**) | `+6.52%` | **`3.000`** (**`742.4x`**) | **`458.0`** |
| `docs_md` | `grid256_dp` (`1n_a0.010`) | `256.0` | `3.00` | `0.6902` (**`99.15%`**) | **`+1.06%`** | `2.998` (**`742.8x`**) | `783.0` |
| `docs_md` | `eq_row_matchedK` (`1n_a0.010`) | `3.0` | `3.00` | `0.4146` (`59.56%`) | `+63.13%` | `0.000` | `0.0` |
| `src_rs` | `oracle_kinetic` (`1n_a0.010`) | `198,991.5` | `4.00` | `0.6864` (`100.0%`) | `0.00%` | `1,165.68` (`1.0x`) | `59,231.6` |
| `src_rs` | `alpha_split_dp` (`1n_a0.010`) | `128.8` | `3.75` | `0.6791` (**`98.94%`**) | `+10.16%` | **`2.001`** (**`582.6x`**) | **`229.9`** |
| `src_rs` | `grid256_dp` (`1n_a0.010`) | `256.0` | `4.00` | `0.6822` (**`99.38%`**) | **`+1.75%`** | `2.001` (**`582.6x`**) | `783.0` |
| `src_rs` | `eq_row_matchedK` (`1n_a0.010`) | `4.0` | `4.00` | `0.3913` (`57.01%`) | `+58.81%` | `0.000` | `0.0` |
| `repo_json` | `oracle_kinetic` (`1n_a0.010`) | `235,475.2` | `2.75` | `0.7273` (`100.0%`) | `0.00%` | `1,329.53` (`1.0x`) | `67,926.4` |
| `repo_json` | `alpha_split_dp` (`1n_a0.010`) | `152.2` | `2.75` | `0.7146` (**`98.26%`**) | `+3.63%` | **`1.996`** (**`666.1x`**) | **`322.4`** |
| `repo_json` | `grid256_dp` (`1n_a0.010`) | `256.0` | `2.75` | `0.7263` (**`99.86%`**) | **`+0.58%`** | `2.343` (**`567.4x`**) | `783.0` |
| `repo_json` | `eq_row_matchedK` (`1n_a0.010`) | `2.8` | `2.75` | `0.5285` (`72.67%`) | `+49.52%` | `0.000` | `0.0` |
| `src_rs` | `alpha_split_dp` vs `grid256_dp` (`n/2`) | `128.8` / `256` | `9.75` / `8.0` | `82.8%` vs **`100.4%`** | `+202.5%` vs **`+32.5%`** | `1.996` (`907x`) both | `230` / `783` |

*All-150-block 64 KiB cap obstruction (`q2_coarsening_all150.tsv`):* `alpha_split_cap64k` (`K = 34.6–38.5`) yields `L_in = 11.40%` (`wikidata`), `11.53%` (`docs_md`), `20.56%` (`src_rs`), `17.58%` (`repo_json`) vs naive `eq_64k` (`K = 12.8–14.0`): `9.44%`, `11.36%`, `21.14%`, `17.33%`.

## Part 3 — Theorem 6 shortcut utilization law (`150` real BWT blocks, `W = 65,536` primary)

| corpus (`blks`) | `opt`: $p_{\text{stay}}$ / util / **wasted** | `mid`: $p_{\text{stay}}$ / util / wasted | `low`: $p_{\text{stay}}$ / **util** / wasted | max `|exec - (W+O)/2|` | `W=131,072` `opt` wasted vs `low` |
|---|---:|---:|---:|---:|---:|
| `wikidata` (`116`) | `0.3630` / `72.89%` / **`27.11%`** | `0.0150` / `98.63%` / `1.37%` | `0.0000` / **`100.00%`** / `0.00%` | `1` | `35.36%` vs `0.07%` |
| `docs_md` (`13`) | `0.4393` / `71.10%` / **`28.90%`** | `0.0729` / `93.33%` / `6.67%` | `0.0000` / **`100.00%`** / `0.00%` | `1` | `31.09%` vs `5.17%` |
| `src_rs` (`10`) | `0.6979` / `63.33%` / **`36.67%`** | `0.1604` / `88.67%` / `11.33%` | `0.0885` / **`95.23%`** / `4.77%` | `1` | `43.76%` vs `7.86%` |
| `repo_json` (`11`) | `0.6972` / `57.05%` / **`42.95%`** | `0.1515` / `88.12%` / `11.88%` | `0.0035` / **`99.66%`** / `0.34%` | `1` | `38.93%` vs `7.69%` |

## Part 4 — Q3 causal locality-to-consumption & paid frontier (`base` and `jcc32`, 9 rotated repeats)

### Causal matched-width pairs (Q3a threshold: `CI upper < 0.98x` on `>= 2/4` corpora across BOTH builds)

| causal pair (`cache`) | `wikidata` (`base` / `jcc32`) | `docs_md` (`base` / `jcc32`) | `src_rs` (`base` / `jcc32`) | `repo_json` (`base` / `jcc32`) | pass both |
|---|---|---|---|---|---:|
| `hot64_opt_1l_vs_low` (`warm`) | `0.999[0.97,1.14]` / `1.056[0.91,1.11]` | `1.012[0.99,1.03]` / `1.032[0.97,1.11]` | `0.998[0.94,1.11]` / `1.024[0.96,1.15]` | `1.013[0.98,1.04]` / `1.001[1.00,1.02]` | **`0 / 4`** |
| `hot64_opt_1l_vs_low` (`cold`) | `1.018[0.98,1.15]` / `0.973[0.94,1.03]` | **`1.098[1.03,1.31]`** / `0.990[0.95,1.06]` | `1.024[0.98,1.08]` / `1.005[0.95,1.06]` | `1.002[0.97,1.12]` / `1.000[0.97,1.02]` | **`0 / 4`** |
| `hot64_opt_4l_vs_low` (`warm`) | `1.042[0.91,1.15]` / `0.999[0.92,1.05]` | `1.000[0.92,1.16]` / `1.025[0.95,1.06]` | `1.020[0.98,1.08]` / `0.971[0.96,1.00]` | `0.938[0.89,1.00]` / `1.000[0.96,1.03]` | **`0 / 4`** |
| `hot64_opt_4l_vs_low` (`cold`) | `1.032[0.94,1.10]` / `1.000[0.96,1.06]` | `0.922[0.88,1.01]` / `1.029[0.97,1.06]` | `1.041[0.96,1.21]` / `1.001[0.96,1.04]` | `0.987[0.95,1.07]` / `1.000[0.96,1.04]` | **`0 / 4`** |
| `paid_hot64_opt_vs_low` (`warm`) | `1.000[0.97,1.10]` / `1.007[0.91,1.07]` | `0.983[0.93,1.23]` / `1.015[0.97,1.06]` | `0.988[0.91,1.06]` / `0.961[0.91,1.04]` | `0.931[0.89,0.98]` / `1.001[0.95,1.03]` | **`0 / 4`** |
| `paid_hot64_opt_vs_low` (`cold`) | `0.970[0.92,1.02]` / `1.034[0.91,1.12]` | `1.051[0.87,1.10]` / `0.978[0.93,1.03]` | `0.979[0.93,1.07]` / `0.999[0.96,1.04]` | `0.962[0.92,1.14]` / `0.974[0.96,1.04]` | **`0 / 4`** |
| `slab_dp_4l_vs_eq64k` (`warm`) | **`1.132[1.08,1.17]`** / **`1.111[1.06,1.26]`** | **`1.094[1.09,1.12]`** / **`1.164[1.07,1.24]`** | **`1.123[1.08,1.17]`** / **`1.133[1.09,1.17]`** | **`1.102[1.06,1.14]`** / **`1.128[1.06,1.15]`** | **`0 / 4`** |
| `paid_slab_dp_vs_eq64k` (`cold`) | **`1.141[1.00,1.23]`** / **`1.109[1.06,1.23]`** | **`1.251[1.06,1.35]`** / **`1.293[1.23,1.37]`** | **`1.232[1.17,1.31]`** / **`1.249[1.23,1.29]`** | **`1.200[1.08,1.25]`** / **`1.217[1.18,1.24]`** | **`0 / 4`** |

### Construction–consumption–memory frontier (`jcc32` L3-cold 4-lane vs `base` reference; ratios vs `ctrl_u32_4l`)

| arm (`peak KiB / blk`, `vs ctrl`) | `wikidata` (`12` blks): `sel+ext` / walk / **paid** | `docs_md` (`13` blks): `sel+ext` / walk / **paid** | `src_rs` (`10` blks): `sel+ext` / walk / **paid** | `repo_json` (`11` blks): `sel+ext` / walk / **paid** | Q3b / Q3c |
|---|---|---|---|---|---|
| `ctrl_u32_4l` (`4,031–4,438`, `1.00x`) | `0.0ms` / `136.0ms` (`1.00x`) / `115.5ms` (`1.00x`) | `0.0ms` / `139.6ms` (`1.00x`) / `111.9ms` (`1.00x`) | `0.0ms` / `88.0ms` (`1.00x`) / `75.9ms` (`1.00x`) | `0.0ms` / `103.9ms` (`1.00x`) / `86.9ms` (`1.00x`) | baseline |
| `prod_segmented` (`mibz2` 32-lane) | — / — / **`0.345x [0.31,0.35]`** | — / — / **`0.396x [0.39,0.43]`** | — / — / **`0.414x [0.39,0.43]`** | — / — / **`0.414x [0.38,0.43]`** | reference |
| `slab_u16_dp_4l` (`6,426–7,075`, `1.59x`) | `19.2ms` / `2.95x` / **`3.36x`** | `43.9ms` / `2.97x` / **`3.69x`** | `27.3ms` / `2.77x` / **`3.27x`** | `24.0ms` / `2.69x` / **`3.29x`** | **FAIL / FAIL** |
| `slab_u16_eq64k_4l` (`6,426–7,075`, `1.59x`) | `15.8ms` / `2.59x` / **`2.91x`** | `12.0ms` / `2.55x` / **`2.89x`** | `11.9ms` / `2.45x` / **`2.61x`** | `12.0ms` / `2.39x` / **`2.70x`** | **FAIL / FAIL** |
| `hot64_opt_4l` (`4,543–4,950`, `1.12x`) | `4.0ms` / `0.973x` / **`1.066x`** | `32.0ms` / `1.000x` / **`1.274x`** | `17.7ms` / `1.000x` / **`1.212x`** | `23.9ms` / `1.000x` / **`1.231x`** | **FAIL / FAIL** |
| `hot64_mid_4l` (`4,543–4,950`, `1.12x`) | `4.0ms` / `0.984x` / **`0.999x`** | `4.0ms` / `0.993x` / **`1.001x`** | `1.8ms` / `1.004x` / **`1.003x`** | `0.0ms` / `0.995x` / **`1.007x`** | **FAIL / FAIL** |
| `hot64_low_4l` (`4,543–4,950`, `1.12x`) | `8.0ms` / `0.977x` / **`1.074x`** | `28.0ms` / `0.972x` / **`1.320x`** | `15.9ms` / `1.003x` / **`1.217x`** | `23.9ms` / `0.965x` / **`1.230x`** | **FAIL / FAIL** |
| `full_lf2_4l` (`10,417–11,470`, `2.58x`) | `35.9ms` / `0.973x` (`0.89b`) / **`1.381x`** | `39.9ms` / `1.000x` (`0.72b`) / **`1.322x`** | `28.0ms` / `0.976x` (`0.91b`) / **`1.192x`** | `31.9ms` / `0.962x` (`0.97b`) / **`1.187x`** | **FAIL / FAIL** |

*(In `full_lf2_4l`, `(0.72b)` notes the `base`-build ratio where `ctrl_u32_4l` suffered JCC alignment slowdown: `base` `247.5 ms -> jcc32 139.6 ms` on `docs_md`. Full `base` and `jcc32` warm/cold/1-lane/4-lane ratios and all 9 repeats are preserved in `data/q3_{base,jcc32}_{summary,repeats,frontier}.tsv`.)*

## Smallest distinct next questions

1. **For `permutation-product-discovery` (escaping Theorem 6's self-cannibalization law):** Theorem 6 proves that for a 2-step selective $LF^2$ table of fixed size $W$, maximizing contiguous $p_{\text{stay}}$ is the **wrong** objective — the optimal subset is a **maximal independent set** ($p_{\text{stay}} = 0$, $100\%$ utilization, e.g. every second step along orbit chains or disjoint low-$p_{\text{stay}}$ $F$-intervals), OR a **variable-stride $k$-step contraction** (`hot_lf_k`, jumping directly to the exit of each $H$-run instead of fixed $k = 2$, which turns high $p_{\text{stay}}$ from a liability into a `1 / (1 - p_stay)` stride multiplier!). Test whether an orbit-exit contraction on a contiguous high-$p_{\text{stay}}$ core (bounded by `<= 1.25x` memory) escapes both the `u16` width cap and Theorem 6's 2-step ceiling — or whether exit-length variance and multi-byte output packing still keep it behind 32-lane prefetched `Segmented`.
2. **For `permutation-product-discovery` (`grid256_dp` vs alphabet-boundary coarsening):** `grid256_dp` beat `alpha_split_dp` on exact objective gap across every corpus and scale (`+0.46%..+1.75%` vs `+1.33%..+10.16%`) by splitting inside giant ASCII character buckets (`' '`, `'e'`, `'"'`, `'0'`). Any future coarsened structural partitioner on BWT blocks should prefer uniform or quantile row grids over alphabet-anchored boundaries.
3. **For `permutation-atlas-valuation`:** Audit and import this receipt (Theorems 5–6, Q1 core-and-dust suppression, Q2 run-space coarsening frontier, Q3 causal falsification of contiguous $p_{\text{stay}}$ for selective $LF^2$, 64 KiB `u16` slab-width obstruction, and `jcc32` alignment diagnostic).
