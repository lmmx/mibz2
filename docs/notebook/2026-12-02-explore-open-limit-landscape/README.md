# Cold Exploration: The `OpenCells` Strip-Selection (`LIMIT`) Landscape After 4-Lane Emission

- **Claim:** `explore` (recurring, smooth zone, zero `src/` edits)
- **Pinned baseline (`origin/master`):** `bff974f7150bed44556e90f88af59c941e845613` (`mibz2 0.5.23`, default features)
- **Toolchain:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, Valgrind Callgrind (`--cache-sim=yes`)
- **Hardware (local diagnostic only, NOT physical i9-10900K):** 2-vCPU `Intel(R) Xeon(R) CPU @ 2.30GHz` (AVX2, BMI1, BMI2, POPCNT; Haswell/Broadwell class)
- **Pinned corpora (SHA-256 verified):**
  - `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 Wikimedia blocks, **233 Open-admitted blocks** totalling `209,697,662` B decoded, `16,320,934` run records, `15,141,602` maximal runs)
  - `text.bz2` (`ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed`, pinned `v0.5.22` tree via `ab gen`, **8 blocks**, `6,635,267` B decoded, `1,475,719` run records, `1,463,304` maximal runs)

## Motivation

`src/open.rs:946` hardcodes `LIMIT = 16` (runs of width `<= 16` retained; `> 16` eliminated as thick strips). That threshold was chosen on 18–21 November 2026 before `OutQ16`, `Narrow` endpoint links, and the 30 November promotion of the 4-lane forward emission walk (`src/open/lanes.rs`). Meanwhile, `2026-12-02-explore-machine-capacity` showed that on the path to 10 GB/s (`<= 10.3 Ir/B` budget vs `18.75 Ir/B` shipped), Open construction + walk account for ~60% of total decoder instructions.

This cold exploration tests four questions directly on the verbatim shipped `Open` kernel (`endpoint.rs`, `lanes.rs`, `outq.rs` copied under `probe/src/open/`, `#![forbid(unsafe_code)]`, 100% byte-for-byte verified against `mibz2::bwt::Segmented::invert_runs` on every block and policy):

1. **Uniform `LIMIT` sweep (`u1..u128`):** Did 4-lane latency hiding shift the post-`lanes` optimum away from `LIMIT = 16`, and how do instructions (`Ir`), 256 KiB L2 misses, 2 MiB (8W-slice i9) L3 misses, peak kernel memory, and real wall time trade off across phases?
2. **Non-uniform byte-selective thick-strip selection:** Does concentrating thick strips on high-mass or high-mean-run-width bytes (`topK_lL`, `meanM_lL`, `topmeanK_lL`) beat uniform `width > L` at matched retained rows `m`?
3. **Per-block density-adaptive `LIMIT(r/n)`:** Does optimal `L*(block)` vary with `r/n` across the 233 Open Wikidata blocks?
4. **`text.bz2` across `LIMIT = 1..128`:** Is `text` merely mis-thresholded at `LIMIT = 16`, or fundamentally slower in `Open` than `Segmented` at every `LIMIT`?

---

## Finding 1: Post-`lanes` Optimum Shifted to `LIMIT = 24..32`, Masked by Two Coupled Invariants

### Exact 4-Phase Deterministic Instruction & Cache Anatomy (233 Open Wikidata Blocks, `209.7 MB`)

Measured with `valgrind --tool=callgrind --cache-sim=yes` at exact i9-10900K L1d/L2 (`32 KiB 8-way L1d`, `256 KiB 4-way L2`; `results/cg_wiki_l2_256k.tsv`) and 8-worker per-worker L3 slice (`2 MiB 16-way LL`, closest power-of-two to `20 MiB / 8 = 2.5 MiB`; `results/cg_wiki_l3_2m.tsv`):

| Policy | Total Open `Ir` (M) | `Ir/B` | `Pass1` (M) | `Induced` (M) | `Wire` (M) | `Walk` (M) | `256K L2` `DLmr` (M) | `Walk L2` `DLmr` (M) | `2M L3` `DLmr` | `2M L3` `Walk` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `u8` | 3,090.1 | 14.74 | 1,042.2 | 1,197.7 | 101.0 | 748.0 | 18.57 | 15.87 | — | — |
| `u16` (shipped) | **2,803.4** | **13.37** | **1,050.2** | **727.2** | **93.4** | **931.6** | **20.34** | **18.61** | **521,576** | **354** |
| `u16_wide` (codegen ctrl) | 2,758.2 | 13.15 | 1,005.1 | 727.2 | 93.4 | 931.6 | 20.35 | 18.61 | — | — |
| `u24` (`push_wide`) | 2,710.4 | 12.93 | 1,017.7 | 543.9 | 93.2 | 1,054.7 | 22.97 | 21.25 | 524,933 | 629 |
| **`u32` (`push_wide`)** | **2,709.7** | **12.92** | **1,026.3** | **444.5** | **94.6** | **1,143.6** | **25.11** | **23.34** | **518,863** | **2,100** |
| `u48` (`push_wide`) | 2,747.6 | 13.10 | 1,041.0 | 334.0 | 96.8 | 1,275.2 | 28.40 | 26.53 | 526,929 | 5,604 |
| `u64` (`push_wide`) | 2,794.7 | 13.33 | 1,052.4 | 276.4 | 98.6 | 1,366.9 | 30.76 | 28.81 | — | — |
| `u32_orig` (untouched `OutQ16`) | 2,871.1 | 13.69 | **1,187.7** | 444.5 | 94.6 | 1,143.6 | 25.11 | 23.35 | — | — |
| `top32_l8` (matched `m` to `u48`) | 3,637.3 | 17.35 | 1,212.5 | 943.4 | 144.3 | 1,331.7 | 29.54 | 26.94 | — | — |

Key architectural discoveries from this table:

1. **`Pass1` (`maximal` + `OutQ16`) is the single largest instruction consumer in shipped `Open`:** `1,050.2M Ir` (`5.01 Ir/B`, **37.5%** of Open, 99.6% L1d hit) — larger than both `lanes::walk` (`931.6M Ir`, 33.2%) and `endpoint::induced` (`727.2M Ir`, 25.9%). `Wire` is only `93.4M Ir` (3.3%). Moreover, `Pass1` is nearly invariant to `LIMIT` (`1,005–1,052M Ir`), so moving toward 10 GB/s requires eliminating `Pass1` (`mtf-fold` / `default-a5a6a-fast-build`), not just tuning `LIMIT`.
2. **Pure `LIMIT` shift (`16 -> 32`) cuts `Induced` by `−38.9%` (`−282.7M Ir`) at zero 8W-L3 penalty:** Comparing matched `push_wide` codegen (`u16_wide` vs `u32`), `Induced` drops `−282.7M Ir` while `Walk` rises `+212.0M Ir` and `Pass1` `+21.3M Ir` (net `−48.5M Ir = −1.76%`; `−93.7M Ir = −3.34%` vs shipped `u16`). At 2 MiB per-worker L3 slice, `u32` has **zero L3 cliff** (`518,863` total `DLmr` vs `u16`'s `521,576`; `Walk` L3 read misses are only `2,100` across 233 blocks, 99.995% L3 hit). At 256 KiB L2, `u32` trades `−282.7M` serial ALU/branch instructions for `+4.73M` L2 read misses (`+25.4%`) that `lanes::walk` hides across 4 lanes.
3. **Coupled Invariant #1 — `OutQ16::push` (`src/open/outq.rs:178`) hardcodes `w <= 16`:** Bumping `LIMIT` to `32` without generalizing `OutQ16::push` (`u32_orig`) sends all `17..=32` runs into `#[cold] push_slow`, adding **`+161.4M` `Pass1` instructions (`+15.7%`)** and flipping a `−2.5%` JCC-32B speedup into a `+1.9%` regression.
4. **Coupled Invariant #2 — `Cap::dense(n)` (`src/open.rs:963-965`) silently ejects dense Wikidata blocks to `Segmented`:** See `results/peakmem_wikidata_open.tsv`:

| Policy | `max_m` | `max_ns` | `max_arena_kib` | `max_kernel_kib` | `delta/worker` vs `u16` | `cap_m_exceeded` (of 35 dense Wikidata blocks) |
|---|---:|---:|---:|---:|---:|---:|
| `u12` | 219,649 | 5,828 | 858.0 | 1,032.7 | −22.0 KiB | 0 |
| `u16` (shipped) | 231,600 | 5,264 | 904.7 | 1,054.7 | 0.0 KiB | 0 |
| `u20` | 239,727 | 4,294 | 936.4 | 1,054.5 | −0.2 KiB | 0 |
| `u24` | 246,719 | 4,033 | 963.7 | 1,070.7 | +16.0 KiB | **1** |
| `u32` | 258,542 | 3,587 | 1,009.9 | 1,096.6 | +41.9 KiB | **5** |
| `u48` | 286,487 | 2,706 | 1,119.1 | 1,184.7 | +130.0 KiB | **13** |

Without raising `Cap::dense` (`DENSE_M = 256_000`, `0.27 * n`) alongside `LIMIT`, 1 (`u24`) to 5 (`u32`) Wikidata blocks fail `within_cap` and fall back to `Segmented` (`+6.5–8.4 MiB/worker` RSS). With `Cap::dense` recalibrated, peak per-worker `Kernel` memory rises only `+16.0 KiB` (`u24`, `+0.13 MiB` across 8W) or `+41.9 KiB` (`u32`, `+0.33 MiB` across 8W = `+0.32%` of 103 MiB) because `spelling`/`dict`/`bands` shrinkage (`−63.2 KiB` at `u32`) offsets 60% of `edges`'s `+105.2 KiB` growth.

### Paired Local Wall Timings (233 Open Wikidata Blocks, `n = 9` Interleaved Rounds, Pinned CPU 0)

Clean uncontended runs (`results/bench_wiki_{default_warm_clean,jcc_warm_clean,jcc_cold64m_clean}.tsv`) plus earlier default L3-cold run (`results/bench_wiki_default_cold64m.tsv`):

| Regime | `u16` (shipped) | `u16_wide` (ctrl) | `u24` | `u32` (`push_wide`) | `u32_orig` (untouched `OutQ16`) | `u48` |
|---|---:|---:|---:|---:|---:|---:|
| Default WARM | `1.0000` (985.6 ms) | `1.0048 [0.986, 1.024]` | `1.0039` | **`0.9841 [0.9664, 1.0021]`** (7/9) | `0.9907` | `0.9921` |
| Default COLD64M | `1.0000` (996.5 ms) | `1.0201 [0.985, 1.057]` | `0.9950` | **`0.9786 [0.9619, 0.9956]`** (7/9) | `1.0124 [0.995, 1.030]` | `0.9975` |
| JCC-32B WARM | `1.0000` (866.5 ms) | `1.0034 [0.995, 1.012]` | `0.9819 [0.964, 1.000]` (7/9) | **`0.9749 [0.9614, 0.9886]`** (8/9) | **`1.0186 [1.0012, 1.0363]`** | `1.0098` |
| JCC-32B COLD64M | `1.0000` (870.2 ms) | `1.0003 [0.988, 1.013]` | **`0.9841 [0.9708, 0.9976]`** (7/9) | **`0.9725 [0.9514, 0.9941]`** (7/9) | `0.9942 [0.986, 1.002]` | `0.9982` |

`u16_wide` matches `u16` within `+0.03%..+0.48%` in clean runs (confirming zero wall-time artifact from `push_wide` at `LIMIT = 16`), while `u32` beats `u16` disjointly in JCC-32B WARM (`0.9749`), JCC-32B COLD64M (`0.9725`), and Default COLD64M (`0.9786`).

---

## Finding 2: Uniform Width Cutoff `w > L` Uniquely Dominates Byte-Selective Strip Policies

Across all 27 exact policies on Wikidata (`results/census_wikidata_open.tsv`) and `text` (`results/census_text.tsv`), the ratio **`steps / ns` is nearly invariant** (`3.16–3.79` on Wikidata; `3.31–4.29` on `text`). Because every eliminated strip costs ~3.5 elimination steps regardless of width while removing `w` retained rows, minimizing elimination work for a fixed retained-row budget `m` is a knapsack problem uniquely solved by the uniform width cutoff `w > L`.

At matched `m`:
- **`u48`** (`m = 38.41M`, `18.32%`): `ns = 322,797`, `steps = 1.224M`, `induced = 334.0M Ir`, total `2,747.6M Ir`, `0/233` spirals.
- **`top32_l8`** (`m = 39.02M`, `18.61%`): `ns = 1,039,920` (**3.22×**), `steps = 3.302M` (**2.70×**), `induced = 943.4M Ir` (**2.82×**), total `3,637.3M Ir` (**+32.4%**), `101/233` spirals, and `1.379×` JCC warm wall vs `u16`.

Every other non-uniform policy (`top8_l4`, `top16_l4/8`, `top32_l4/12`, `mean8_l4`, `mean16_l8`, `topmean16_l4`, `topmean32_l8`) sits strictly inside the Pareto-dominated region behind `uL`.

---

## Finding 3: Per-Block Optimal `L*(block)` Is Flat Across `r/n`

Across all 233 Open Wikidata blocks (`results/blockopt_wikidata_jcc.tsv`, JCC-32B best-of-5 per block over `L ∈ {2, 4, 8, 12, 16, 24, 32, 48, 64}`):

- Distribution of `best_L`: `12` (3), `16` (19), `24` (73), **`32` (89)**, `48` (38), `64` (11). **211/233 blocks (90.6%) prefer `L >= 24`.**
- Median `L*` is `24–32` across every `r/n` bin (`[0.04, 0.06)` through `[0.15, 0.25)`). Removing block 278's single VM burst outlier (`10.99 ms` on `u16`), a per-block oracle buys only ~1–2% over fixed `u32`, so density-adaptive `LIMIT(r/n)` is not worth branching complexity.

---

## Finding 4: `text.bz2` Loses to `Segmented` Across Every `LIMIT ∈ {1..128}`

On all 8 pinned `v0.5.22` `text` blocks (`6.64 MB`, `r/n = 0.222`; `results/census_text.tsv`, `results/bench_text_{default,jcc}_warm.tsv`, `n = 15` interleaved):

- **`Segmented`**: `72.4 ms` JCC-32B (`73.6 ms` default) — `1.000×`.
- **Best `Open` (`u16`)**: `155.7 ms` JCC-32B (`2.139× [2.086, 2.194]`, 0/15 wins), `167.1 ms` default (`2.197× [2.093, 2.306]`).
- Below `u16` (`u4..u12`), `m` shrinks (`29%..46%`), but `dict_len` exceeds `31 - bits` and knocks 5–7 of the 8 blocks off `lanes::walk` onto XOR/wide edges, pushing wall time to `2.54×–4.58×` `Segmented`.
- Above `u16` (`u24..u64`), `m` climbs to `56%..68%`, pushing wall time to `2.23×–2.49×` `Segmented`.

`text` is fundamentally unsuitable for `Open`, not merely mis-thresholded at `LIMIT = 16`.

---

## Reproducibility & Caveats

All raw TSVs live under `results/` and the standalone `#![forbid(unsafe_code)]` crate under `probe/`. Reproduce with:

```bash
CARGO_TARGET_DIR="$PWD/target/open-limit-probe-jcc" \
  RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --release --manifest-path docs/notebook/2026-12-02-explore-open-limit-landscape/probe/Cargo.toml
BIN=target/open-limit-probe-jcc/release/open-limit-landscape
$BIN census target/corpora/wikidata.bz2 --open-only
$BIN census target/corpora/gen/text.bz2
$BIN peakmem target/corpora/wikidata.bz2 --open-only
taskset -c 0 $BIN bench target/corpora/wikidata.bz2 --open-only --rounds 9 u16 u16_wide u12 u20 u24 u32 u48 u32_orig
```

**Caveats:**
1. All wall timings are single-thread diagnostics on a 2-vCPU Haswell/Broadwell VM, not physical i9-10900K target measurements. Under the calibrated VM-to-i9 transfer prior (`vm-i9-transfer-ledger`), `u32`'s `−2.5%` Open-kernel gain (trading serial ALU `Induced` work for 4-lane L2 misses) translates to a modest `~−1.0..−1.5%` on full Wikidata worker wall — worthwhile to test alongside `default-a5a6a-fast-build` / `mtf-fold` (which already touch `OutQ16`), not a standalone 10 GB/s breakthrough.
2. When `a6b-overlay-dict-route-scoped-rescue` cuts `endpoint::induced` by ~18–20%, the `Induced` vs `Walk` balance will shift slightly downward (closer to `LIMIT = 24`).
3. No new `idea` claim was opened (consolidation pressure is elevated at 26 ideas vs target 24, and `default-a5a6a-fast-build` / `mtf-fold-streaming-admission` already own the `src/open.rs` + `src/open/outq.rs` surface where `LIMIT = 24..32` + `push_wide` + `Cap::dense` belong).
