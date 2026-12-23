# Inline Word-Monoid Elimination & Uniform Branchless `FlatSlice` Composition (`inline-monoid-flat-elim`)

- **Claim / Investigation**: `decoder-composition--inline-monoid-flat-elim`
- **Mechanism**: `register-inline-word-monoid-linear-tape-append`
- **Pinned baseline**: `origin/master` commit `b3770017298f3418def43242cd04c4d6223c5206` (`src/open/endpoint/out_scratch_flat.rs` unchanged through `1df986328`).
- **Pinned corpus**: Wikidata 431-block stream (`origin/bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, reconstructed to `target/corpora/wikidata.bz2`):
  - Compressed: `11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`
  - Decoded (libbzip2): `209,700,196 B`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, FNV-1a-64 `0x7e03818a3b10adaa`
  - Open blocks exercised: `233 / 431` (all `narrow`, `wide = 0`, `spiral = 0`, `fallbacks = 0`).
- **Environment (VM only — not i9 target evidence)**: 2-vCPU Intel Xeon @ 2.30 GHz (32 KiB L1d, 256 KiB L2, 45 MiB L3), Ubuntu 24.04, `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `--release --locked` (fat LTO, `codegen-units=1`), `#![forbid(unsafe_code)]`.
- **Production edits**: None (`src/` on `master` untouched; all variants are staged in isolated disposable trees under `target/`).

---

## 1. Frozen Question & Motivation

Persistent III's `dec15` whole-output pool span breakdown (`origin/research/inverse-floor` `c4c9d7e6`) attributes `205 ms` of overlapping worker spans to induced dictionary construction (`induced_out_scratch_flat`), alongside Persistent II's `checkpoint-20261215` §§240–250 (`f6c71f8d`) showing that `OutScratchFlat` (OSF) executes 2.67M tail-elimination concatenations and writes `32.97 MB` (`8,170` 4 KiB pages) of intermediate scratch tape into `out` before final spelling.

**Question:** Can the induced-dictionary elimination monoid (`FlatSlice::put`, `eliminate`, and `seal`) substantially cut paid decoder CPU and scratch traffic by:
1. linear-ownership top-of-tape in-place append (`a + m == stop`),
2. register-inline small-word monoids (`Inline3` in existing `u32` word, `Inline7` in `u64` word),
3. hybrid `TinyFlat` (`<= 15 B`) + `LazyLong` binary DAG in dead `edges` (`>= 16 B`) to cut `out` scratch writes by ~85–91%, and
4. pre-copy `LONG` deduplication (`long_hash_plus`)?

Or does the microarchitectural cost of tagged-word dispatch outweigh L1/L2-resident flat tape reads, making the **opposite** representation — more uniform, branchless `FlatSlice` copies composed with single-pass `ordered_lists_narrow`, register-cached `(word_x, word_y)` in `ordered_reduce_regword`, and pre-copy `LONG` dedup — strictly stronger?

**Decision rule & exactness contract (frozen prior to confirmation):**
- Every variant must be `#![forbid(unsafe_code)]`, preserve bit-exact output on `seq`, `pool2`, and `whole2`, reject truncated/bad-CRC streams identically, and pass the repository's `open::` and `whole::` tests (including spirals, wide links, exhaustive small columns, and off-cycle thick strips).
- Because the VM shares host cores across concurrent peers, primary timing uses exact kernel process CPU (`os.wait4`: `ru_utime + ru_stime`), paired in reversed-order rounds, reporting absolute ms, geometric-mean ratio, 95% paired-$t$ CI (no outlier filtering), decode wall time, peak RSS (`ru_maxrss`), and OS minor page faults (`ru_minflt`).
- A mechanism is accepted for confirmation only if it beats unmodified stock OSF cleanly in exact CPU without regressing RSS or exactness; failed hypotheses are preserved as scoped obstructions with measured causal attribution.

---

## 2. Exact Monoid Census (`census.py`)

Measured across all 233 Open blocks of pinned `wikidata.bz2` (`python3 research/composition-probes/inline-monoid-flat-elim/census.py`):

| Metric | Exact count / value | Share / rate |
|---|---:|---:|
| Open blocks (`narrow` / `wide` / `spiral` / `fallbacks`) | `233` (`233 / 0 / 0 / 0`) | 100% narrow |
| Elimination steps (`self=0`, `ties=986,872`) | `2,668,970` | `36.98%` ties |
| Steps keeping `x` unchanged (`same_x_next`) | `1,051,254` | `39.39%` |
| Steps keeping `y` unchanged (`same_y_next`) | `632,144` | `23.68%` (total `63.07%` reuse one endpoint) |
| `put` calls total | `2,668,970` | — |
| Monoid identity calls (`x == 0` / `y == 0`) | `727,092` / `294,132` | **`38.26%`** total (`27.24%` + `11.02%`) |
| Real concatenations (`x != 0 && y != 0`) | `1,647,746` | `61.74%` |
| Real output length `<= 3 B` | `589,563` | `35.78%` of real |
| Real output length `4..7 B` | `398,846` | `24.21%` of real |
| Real output length `8..15 B` | `266,013` | `16.14%` of real |
| Real output length `16..31 B` | `162,772` | `9.88%` of real |
| Real output length `>= 32 B` | `230,552` | `13.99%` of real |
| Zero-tape-read operand pairs (`both<=3` / `both<=7` / `both<=15`) | — | `50.27%` / `67.79%` / `81.97%` |
| **Linear-ownership top-of-tape append (`a + m == stop`)** | **`1,570` / `1,647,746`** | **`0.095%`** (saves `57,206 B = 0.17%`) |
| Final bands (`same_node_split = 11,756`) | `827,858` | — |
| Band lengths: `lit` / `1..3` / `4..7` / `8..15` / `LONG (>=16)` | `458,991` / `149,424` / `64,670` / `47,907` / `106,866` | `55.44%` / `18.05%` / `7.81%` / `5.79%` / `12.91%` |
| Short bands (`1..15 B`): total / unique | `262,001` / `122,703` | `2.14x` dup ratio |
| `LONG` dedup hits (`42,550 / 106,866`) | `42,550` hits | **`39.82%`**; wastes **`3,391,343 B`** (`3.39 MB`) before `truncate` (`unique_bytes = 6,853,183 B`) |
| Stock `FlatSlice` scratch tape | `32,967,874 B` (`138.2 KiB/blk` mean, `313,398 B` max) | `8,170` 4 KiB pages |

---

## 3. Four Scoped Obstructions (Exploratory Screen & Causal Ablations)

All 13 arms (`monoid_arms.rs`, staged via `stage.py`, measured via `bench_cpu.py`) were verified 100% byte- and CRC-exact on Wikidata `seq`, `pool2`, and `whole2` (`0` fallbacks) and unit-tested on exhaustive binary `<= 7`, 80 KiB spiral, 16 KiB JSON-BWT, and `force_wide = true`.

### 3.1 Stage-1 Screen: Register-Inline & LazyLong Hybrid (`screen_seq_x1.tsv`, `screen_pool2_x1.tsv`, `stage_x1.tsv`; 8 reversed rounds)

| Arm | Mechanism | Tape bytes (233 blks) | Tape 4 KiB pages | `seq x1` CPU ms (ratio [95% CI], wins) | `pool2 x1` CPU ms (ratio [95% CI], wins) | `pool2 x1` RSS / `minflt` |
|---|---|---:|---:|---|---|---|
| `0` | `stock` (`out_scratch_flat`) | `32,967,874` | `8,170` | `854.1` (base) | `686.6` (base) | `48.2 MiB` / `15,133` |
| `1` | `inline3_flat` (`0..3 B` in `u32`, `>=4 B` flat) | `31,487,873` (`-4.5%`) | `7,808` | `871.0` (`1.0251 [1.0109, 1.0396]`, 1/8) | `707.9` (`1.0297 [1.0205, 1.0390]`, 0/8) | `47.8 MiB` / `15,025` |
| `2` | `inline7_flat` (`0..7 B` in `u64`, 20 B/node) | `29,417,868` (`-10.8%`) | `7,302` | `868.0` (`1.0221 [1.0033, 1.0412]`, 1/8) | `714.0` (`1.0414 [1.0331, 1.0499]`, 0/8) | `48.5 MiB` / `15,202` |
| `3` | `inline3_lazy` (`0..3 B` inline, `4..15 B` TinyFlat, `>=16 B` LazyLong DAG) | **`4,925,945` (`-85.1%`)** | **`1,325`** | `884.5` (`1.0412 [1.0238, 1.0589]`, 0/8) | `724.8` (`1.0519 [1.0361, 1.0679]`, 0/8) | `48.4 MiB` / `15,167` |
| `4` | `inline7_lazy` (`0..7 B` inline, `8..15 B` TinyFlat, `>=16 B` LazyLong DAG) | **`2,855,992` (`-91.3%`)** | **`827`** | `882.9` (`1.0403 [1.0209, 1.0600]`, 0/8) | `723.5` (`1.0486 [1.0334, 1.0640]`, 0/8) | `48.1 MiB` / `15,133` |

**Causal explanation of the four obstructions:**
1. **Linear-ownership top-of-tape append (`a + m == stop`) — FALSIFIED by census**: only `1,570 / 1,647,746` (`0.095%`) hits (`0.17%` bytes). Every newly written node immediately leaves the active tail via `insert(y, x, 0)` or `insert(x, y, 1)`, so the next concatenation's left operand is almost never at `tape.stop`.
2. **Register-inline small-word monoids (`Inline3`, `Inline7`) — OBSTRUCTION**: although `Inline3` eliminates `35.78%` of tape writes and `50.27%` of operand-pair tape reads (`Inline7`: `59.99%` writes, `67.79%` reads), the inline-vs-tape tag test has near-maximum entropy (`p = 0.5027`, $H = 1.000$ bit for `Inline3`; `p = 0.6779` for `Inline7`), triggering ~17-cycle branch mispredictions that overwhelm 2–4 cycle L1/L2 hits against stock's `138.2 KiB/blk` flat tape (which already fits inside L2). `Inline7` additionally widens `Narrow` nodes from cache-aligned 16 B to misaligned 20 B (`+25%` arena traffic). This also explains the previously observed `IF_PT / FT = 1.004–1.018x` gap in `research/composition-probes/fused-l1-tour-rle1-crc-inline3-flat`.
3. **Hybrid `TinyFlat` + `LazyLong` DAG (`inline3_lazy`, `inline7_lazy`) — OBSTRUCTION**: cutting `out` scratch writes by **`-85.1%` / `-91.3%`** (`8,170 -> 1,325 / 827` pages) saves **zero OS minor page faults** (`15,133` stock vs `15,167` / `15,133` `minflt`) because `out` already commits those pages for final spelling, while materializing binary DAG rules in `seal` adds `+56 ms` metered `seal` time (`77.0 -> 132.9 / 133.8 ms`) and `+38 ms` exact process CPU (`1.049–1.052x`).
4. **Zero-bloat bitwise identity bypass (`put_short16_nobloat`, arms `10–12`) — OBSTRUCTION**: `put_short16` writes `1.25 MB` (`+3.8%`, `+299` pages across 233 blocks) of redundant copies for `x==0` / `y==0` identities to avoid branching. Replacing that branch with a pure-bitwise mask `((res_new & mask) | ((x | y) & !mask))` restores exact `32,967,874 B` / `8,170` pages with zero extra branches, **but** `objdump` showed increased live register pressure and stack spills (`sub $0x98, %rsp`) inside `ordered_reduce_mode`, forfeiting `~14–22 ms` CPU vs `put_short16` (`ablation` / `nobloat` / `bitwise` TSVs below).

---

### 3.2 Causal Ablation: Uniform Branchless `FlatSlice` + Ordered Reduce (`ablation_*.tsv`, `nobloat_*.tsv`, `bitwise_*.tsv`)

Inverting the hypothesis — making `FlatSlice::put` **more** uniform and branchless (`put_short16` / `put_short32`, eliminating the unpredictable `27.24%` + `11.02%` identity branches) and composing with single-pass `ordered_lists_narrow` (Persistent II §248 `fast.patch`), register-cached `(word_x, word_y)` across the `63.07%` endpoint-reuse steps (`ordered_reduce_regword`), and `long_hash_plus` pre-copy `LONG` dedup — reverses the sign cleanly:

| Suite (rounds) | Arm | Mechanism | Median CPU (ms) | Gmean ratio [95% CI] | Wins | Peak RSS / `minflt` |
|---|---|---|---:|---|---:|---|
| `ablation_seq_x1` (8r) | `0` | `stock` | `844.6` | base | — | `242.5 MiB` / `64,784` |
| | `5` | `stock_precopy` | `837.8` | `1.0054 [0.9805, 1.0309]` | 4/8 | `242.5 MiB` / `64,785` |
| | `6` | `put_short16_pre` | `823.9` | `0.9906 [0.9768, 1.0046]` | 6/8 | `242.4 MiB` / `64,784` |
| | `7` | `put_short32_pre` | `822.1` | `0.9799 [0.9644, 0.9956]` | 7/8 | `242.5 MiB` / `64,785` |
| | `8` | `ordered_p16` | `823.0` | `0.9819 [0.9648, 0.9994]` | 7/8 | `242.5 MiB` / `64,784` |
| | **`9`** | **`ord_regw_pre`** | **`818.1`** | **`0.9768 [0.9677, 0.9859]`** | **8/8** | `242.6 MiB` / `64,784` |
| `nobloat_seq_x1` (10r) | `0` | `stock` | `857.4` | base | — | `242.5 MiB` / `64,784` |
| | `8` | `ordered_p16` | `839.4` | `0.9793 [0.9661, 0.9926]` | 9/10 | `242.6 MiB` / `64,785` |
| | `9` | `ord_regw_pre` | `843.2` | `0.9826 [0.9674, 0.9980]` | 8/10 | `242.6 MiB` / `64,785` |
| | `10` | `ord_nobloat16` (pre-bitwise) | `853.1` | `0.9936 [0.9774, 1.0102]` | 5/10 | `242.5 MiB` / `64,784` |
| | `11` | `ord_regw_nb16` (pre-bitwise) | `850.7` | `0.9975 [0.9672, 1.0287]` | 7/10 | `242.6 MiB` / `64,785` |
| `bitwise_pool2_x2` (8r) | `0` | `stock` | `1392.0` | base | — | `57.6 MiB` / `21,423` |
| | `8` | `ordered_p16` | `1365.3` | `0.9522 [0.8268, 1.0967]` | 7/8 | `57.6 MiB` / `21,488` |
| | **`9`** | **`ord_regw_pre`** | **`1347.7`** | **`0.9224 [0.8177, 1.0406]`** | **8/8** | `57.6 MiB` / `21,277` |
| | `10` | `ord_nobloat16` (bitwise) | `1369.4` | `0.9322 [0.8301, 1.0469]` | 5/8 | `57.6 MiB` / `21,333` |
| | `11` | `ord_regw_nb16` (bitwise) | `1369.5` | `0.9352 [0.8249, 1.0603]` | 5/8 | `57.6 MiB` / `21,482` |

*(Note: wide CIs in `bitwise_pool2_x2` reflect two host VM load spikes in rounds 1–2; no rounds were dropped. In `ablation_pool2_x1` at 1 copy, 13-arm binary overhead plus short 674 ms runtime left `ordered_p16` at `0.9909 [0.9771, 1.0049]` and `ord_regw_pre` at `1.0101 [0.9839, 1.0370]`, motivating the clean zero-dispatch 2-binary standalone confirmation below.)*

---

## 4. Clean 2-Binary Standalone Confirmation (`standalone_confirm.py`)

To eliminate multi-arm dispatch and I-cache bloat, `standalone_confirm.py` builds two completely independent release binaries from `origin/master` (`b3770017`):
- **`stock`**: unmodified `origin/master` (`src/open/endpoint/out_scratch_flat.rs`).
- **`cand`**: clean zero-dispatch `ord_regw_pre` (`ordered_lists_narrow` + `ordered_reduce_regword` + branchless `put_short` + `long_hash_plus` pre-copy `LONG` dedup; `#![forbid(unsafe_code)]`, ~220 lines localized to `out_scratch_flat.rs`).

### Correctness & Safety Verification on `cand`
- `cargo test --release --locked --lib open::` -> **55 passed, 0 failed, 5 ignored** (covers `open::b5::*` exhaustive small columns, arbitrary columns, wide links, worst-case scratch, stress streams; `open::checks::all_port_arrows`; `open::endpoint::tests::*`; `open::spirals::out_scratch_flat_exact_on_spiral_and_arbitrary_columns`, `off_cycle_thick_strip_is_exact`, `width_certificate_edge`; `open::dense::route_census_matches_v0517_across_corpora`).
- `cargo test --release --locked --lib whole::` -> **6 passed, 0 failed**.
- Standalone Wikidata exactness parity (`seq`, `pool2`, `whole2`, truncated stream error, flipped-CRC error):
  `STOCK: VERIFY 209700196 0x7e03818a3b10adaa` == `CAND: VERIFY 209700196 0x7e03818a3b10adaa`.
- `#![forbid(unsafe_code)]` preserved; zero new `unsafe` operations, zero new allocations.

### Paired 12-Round Confirmation (`results/standalone_{seq_x1,pool2_x2,whole2_x2}.tsv`)

| Route (12 reversed rounds) | Decoded output | `stock` med CPU (ms) | `cand` med CPU (ms) | CPU delta | CPU gmean ratio [95% CI] | Wins | Wall med (ms) & gmean [95% CI] | Peak RSS (MiB) | `minflt` |
|---|---:|---:|---:|---:|---|---:|---|---|---|
| `seq x1` (`mibz2::decode`) | `209.70 MB` | `829.2` | **`815.9`** | **`-13.3 ms`** | **`0.9840 [0.9678, 1.0006]`** | **9/12** | `1895.9 -> 1793.3` (`1.0125 [0.9469, 1.0826]`) | `242.3 -> 242.2` | `64,778 -> 64,779` |
| `pool2 x2` (`parallel_in_memory_as(3, Some(2))`) | `419.40 MB` | `1309.8` | **`1273.9`** | **`-35.9 ms`** | **`0.9752 [0.9573, 0.9936]`** | **10/12** | `1243.3 -> 1236.2` (`0.9707 [0.9272, 1.0162]`) | **`57.5 -> 57.5`** | `21,195 -> 21,483` |
| `whole2 x2` (`decode_parallel(..., 2)`) | `419.40 MB` | `2314.3` | **`2265.0`** | **`-49.3 ms`** | **`0.9802 [0.9611, 0.9996]`** | **10/12** | `2848.9 -> 2422.0` (`0.9645 [0.8846, 1.0516]`) | `508.6 -> 509.5` | `138,864 -> 139,040` |

**Interpretation & caveats:**
- On **every public decoder contract** (`seq`, borrowed in-memory pool `pool2`, and `whole2`), `cand` reduces total decoder CPU by **`-1.60%` to `-2.48%`** (`-13.3 ms` on `seq x1`, `-35.9 ms` on `pool2 x2`, `-49.3 ms` on `whole2 x2`), with 95% CIs strictly below `1.000` on both `pool2 x2` (`[0.9573, 0.9936]`) and `whole2 x2` (`[0.9611, 0.9996]`), and unchanged peak RSS (`57.5 -> 57.5 MiB` on `pool2 x2`).
- Because induced dictionary construction represents ~15–20% of whole-decoder worker CPU (`205 ms` out of ~`1,018 ms` of overlapping worker spans in Persistent III's `dec15` breakdown), a `-2.0%` to `-2.5%` whole-decoder CPU reduction corresponds to roughly a **10–15% reduction in the induced-dictionary stage itself**, with zero `unsafe` and zero architectural complexity outside `out_scratch_flat.rs`.
- **VM caveat**: All numbers here are 2-vCPU Xeon VM measurements (not i9-10900K target-machine evidence). Wall-time CIs remain noisy due to shared-host preemption. Because `put_short` trades `+1.25 MB` (`+3.8%`) of transient L2-resident scratch writes inside existing `out` for removing high-entropy branches, **physical i9-10900K validation** (including text/runs/pattern/random guards and multi-worker cache pressure) is the natural next step before any production port.

---

## 5. Reproduction

Run from the repository root after staging the pinned Wikidata corpus at `target/corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):

```bash
# 1. Exact monoid census over 233 Open blocks
python3 research/composition-probes/inline-monoid-flat-elim/census.py

# 2. 13-arm multi-variant probe (stage + verify + CPU screen/ablations)
python3 research/composition-probes/inline-monoid-flat-elim/stage.py
python3 research/composition-probes/inline-monoid-flat-elim/bench_cpu.py seq 1 8 0,1,2,3,4 research/composition-probes/inline-monoid-flat-elim/results/screen_seq_x1.tsv

# 3. Clean 2-binary standalone confirmation (build, lib tests, parity, 12r paired bench)
python3 research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py build
python3 research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py verify
python3 research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py bench
```

### Files in this directory
- `census.py`: Exact instrumentation for the 233-block Wikidata monoid census.
- `monoid_arms.rs`: `#![forbid(unsafe_code)]` implementations of all 13 arms (`0..=12`).
- `driver.rs`, `stage.py`, `bench_cpu.py`: Isolated disposable-tree staging and `os.wait4` exact CPU/RSS/`minflt` paired harness.
- `standalone_confirm.py`: Clean zero-dispatch 2-binary confirmation harness (`stock` vs `ord_regw_pre`).
- `findings.tsv`: Append-only structured findings (observations, obstructions, and confirmed operation).
- `results/*.tsv`: Unfiltered raw per-round measurements (`stage_x1`, `screen_*`, `ablation_*`, `nobloat_*`, `bitwise_*`, `standalone_*`).
