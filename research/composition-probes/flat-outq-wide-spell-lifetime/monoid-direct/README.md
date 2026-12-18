# Word-Monoid Deferred Direct-Spell on 0.5.31 (`monoid-direct`)

**Investigation:** `decoder-composition--flat-outq-wide-spell-lifetime` (PR #3503 controlled follow-up)
**Verdict:** **HOLD** on both `v1` (`monoid`, `monoid_sd`) and `v2` (`monoid_sd_v2`) under the frozen protocols ([`PROTOCOL.md`](PROTOCOL.md), [`PROTOCOL_V2.md`](PROTOCOL_V2.md)). Zero production edits, zero workstation queue changes.

All historical `#3503` dispositions remain untouched: the December 15 lent i9 plan ([`../withdrawn.json`](../withdrawn.json)) stays withdrawn, and the December 16 55-call VM direct grid ([`../results/direct-invalidation.txt`](../results/direct-invalidation.txt)) stays invalidated and unscored.

## 1. Environment, Topology, and Pre-Timing Verification

- **Host:** 4-core Intel Xeon @ 2.30 GHz (`lscpu`: 4 CPUs online `0-3`, 1 thread/core, 15 GiB RAM, `cgroup`: `0::/cmdlauncher.slice`, no mismatched quota).
- **Topology control (before any timing):** Stock `parallel::plan_tests::the_policy_here` passed under both inherited affinity `0-3` and explicit `taskset -c 0-3`.
- **Full Rust library suite (`results/lib_tests_monoid_sd.txt`):** Staged `monoid_sd-lib` (`cargo test --release --locked --lib --features out-scratch-flat -- --test-threads 2`, `taskset -c 0-3`) recorded **284 passed, 0 failed, 6 ignored, 0 unfinished**, including `parallel::plan_tests::the_policy_here`, `placed::contiguous::*`, `open::monoid_tour::tests::exhaustive_binary_word_partitions_up_to_13`, and `adversarial_rle1_seams_long_words_and_tail_boundary`. Staged `v2` unit + contiguous + topology tests (`results/lib_tests_v2_monoid.txt`) also passed with 0 failures.
- **Differential correctness & error parity (`results/verify_all.txt`, `results/verify_v2.txt`):** All arms matched exact `libbzip2`/reference SHA-256 on Wikidata ×4 (`02949df2...`, width `10`), Wikidata ×1 (`3f075e30...`, width `0`), 10 synthetic/multi-stream/positive-growth fixtures, 5 repo guard corpora (`text-x8`, `runs`, `pattern`, `records`, `random`), and exact `ErrorKind`/block/bit on all 11 malformed streams (including `dangling` `RunUnfinished`, `BlockCrc`, `StreamCrc`, `BadOrigPtr`, `Truncated`, `TrailingData`, and second-member corruptions) across both `service` (10W) and `native` (4T) routes.
- **Safety:** `monoid`, `monoid_sd`, and `monoid_sd_v2` are **100% safe Rust (`#![forbid(unsafe_code)]`)** with zero new `unsafe` blocks and zero edits to `src/runs.rs`. The `project` control retains the 8 sites in `unsafe fn front_avx2`/`front_avx2_u8` audited in [`../B5.md`](../B5.md).
- **Route distinction:** The `service` cell substitutes `Machine::service_target()` on a 4-core Xeon VM to exercise the 10-worker direct-placement code path; it is VM diagnostic evidence and does not substitute for physical 10-core i9-10900K qualification.

## 2. Structural Witness (Wikidata ×4, 838,800,784 Output Bytes, Width 10)

| Metric | Stock / Carried | `monoid_sd` (`v1`) | `monoid_sd_v2` (`v2`) |
|---|---:|---:|---:|
| Plans (`1,724` total) / Deferred Open blocks | `1,724` / `0` | `1,724` / `932` | `1,724` / `932` |
| Raw bytes bypassing `buf.pre` | `0` | `838,790,648` (`99.996%`) | `838,790,648` (`99.996%`) |
| `buf.pre` bytes written (non-Open fallback only) | `838,826,228` | `35,580` (`0.004%`) | `35,580` (`0.004%`) |
| `u16` tour pages (`512 B`/page, zero evac) | — | `461,528` (`236.3 MB`) | `461,528` (`236.3 MB`) |
| Exact deferred RLE1 edits (+12 non-Open = `48,116`) | `48,116` | `48,104` | `48,104` |
| Same-worker fast handoffs / queued handoffs | `0` / `1,724` | `229` / `1,495` | `203` / `1,521` |
| Monoid `lit1` (`w < 256`) codes | — | `86,429,228` (`81.3%`) | `86,429,228` (`81.3%`) |
| Monoid `inert` (`fast4 + inert1`) codes | — | `12,068,256` (`11.4%`) | `18,839,680` (`17.7%`) |
| Monoid `slow` codes | — | `7,772,840` (`7.3%`) | `1,001,416` (`0.94%`) |

## 3. Exclusive Heavy-Lock Timing Results (`taskset -c 0-3`)

All timed grids ran inside exclusive `flock -x` windows on `/tmp/mibz2-antigravity-1001-heavy.lock`:
- **Grid v1 window (`results/timing_window.log`):** `2026-12-16T19:15:02Z`–`19:16:19Z` (`LOAD_BEFORE=1.10`, `LOAD_AFTER=5.10`).
- **Grid v2 window (`results/timing_window_v2.log`):** `2026-12-16T19:25:36Z`–`19:26:29Z` (`LOAD_BEFORE=0.87`, `LOAD_AFTER=4.48`).

### 3.1 Primary Cell — Wikidata ×4 (`service` 10W emulated route, 8 paired rounds)

#### Attempt 1 (`v1`, `results/grid1_primary.tsv`, `results/score_summary.txt`)

| Arm | API ms (med) | Wall ms | CPU ms | User ms | Sys ms | RSS MiB | MinFlt | API ratio vs `stock` [95% CI] (W) | CPU ratio vs `stock` [95% CI] |
|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| `stock` | 964.33 | 1152.39 | 3930.18 | 2956.62 | 985.02 | 908.67 | 232,769 | `1.0000` | `1.0000` |
| `spell` | 900.86 | 1100.06 | 3675.53 | 2802.24 | 868.18 | 908.93 | 232,796 | `0.9805 [0.8777, 1.0954]` (5/8) | `0.9788 [0.8831, 1.0848]` |
| `project` | 872.85 | 1075.11 | 3577.07 | 2794.32 | 754.23 | 901.16 | 230,834 | **`0.9302 [0.8761, 0.9877]`** (6/8) | **`0.9260 [0.8719, 0.9835]`** |
| `monoid` | 1516.97 | 1708.79 | 6065.65 | 4895.20 | 1200.50 | 897.12 | 229,768 | `1.5956 [1.4623, 1.7410]` (0/8) | `1.5725 [1.4530, 1.7018]` |
| `monoid_sd` | 1590.15 | 1783.26 | 6438.34 | 5297.05 | 1141.29 | 896.66 | 229,654 | `1.6581 [1.5415, 1.7835]` (0/8) | `1.6426 [1.5332, 1.7597]` |

#### Attempt 2 Rescue (`v2`, `results/grid1_v2_primary.tsv`, `results/score_summary_v2.txt`)

| Arm | API ms (med) | Wall ms | CPU ms | User ms | Sys ms | RSS MiB | MinFlt | API ratio vs `stock` [95% CI] (W) | CPU ratio vs `stock` [95% CI] |
|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| `stock` | 942.89 | 1146.55 | 3868.84 | 2875.91 | 987.48 | 909.17 | 232,892 | `1.0000` | `1.0000` |
| `spell` | 902.04 | 1091.13 | 3659.47 | 2781.94 | 899.60 | 909.55 | 232,976 | `0.9772 [0.9201, 1.0378]` (5/8) | `0.9735 [0.9186, 1.0317]` |
| `project` | 857.64 | 1050.18 | 3535.02 | 2773.30 | 768.71 | 900.76 | 230,738 | **`0.9287 [0.8831, 0.9766]`** (6/8) | **`0.9297 [0.8859, 0.9757]`** |
| `monoid_sd_v2` | 1007.36 | 1223.19 | 4089.38 | 3275.04 | 808.36 | 897.68 | 229,934 | `1.0990 [1.0079, 1.1983]` (2/8) | `1.0876 [1.0019, 1.1806]` |

Key `v2` contrasts: `monoid_sd_v2/spell` API `1.1247 [1.0117, 1.2502]` (1/8), `monoid_sd_v2/project` API `1.1834 [1.1005, 1.2725]` (0/8), `monoid_sd_v2/stock` User `1.1330`, Sys **`0.9489`**, RSS **`0.9875`** (`-11.5 MiB`), MinFlt **`0.9874`** (`-2,958`).

### 3.2 Native 4T & Guard Cells (`v2`, 4 paired rounds each)

- **Native 4T Wikidata ×1 (`width=0`):** `monoid_sd_v2/stock` API `0.9685 [0.8910, 1.0526]` (3/4), CPU `0.9584 [0.9068, 1.0129]`, RSS `1.0004`. (`project/stock` API `0.9781`, CPU `0.9942`; in Grid v1 `0.9518` API, `0.9374` CPU.)
- **Guard `text-x8` (`width=8`):** `monoid_sd_v2/stock` API `1.0269 [0.9789, 1.0773]`, CPU `1.0315 [0.9620, 1.1061]`, RSS `1.0196`.
- **Guard `runs` (`width=0`):** `monoid_sd_v2/stock` API `0.9478 [0.8662, 1.0370]`, CPU `0.9507 [0.8842, 1.0222]`, RSS `1.0000`.
- **Guard `records` (`width=3`):** `monoid_sd_v2/stock` API `0.9345 [0.7680, 1.1372]`, CPU `0.9612 [0.8325, 1.1099]`, RSS `0.9988`.
- **Guard `random` (`width=3`):** `monoid_sd_v2/stock` API `0.8783 [0.6748, 1.1430]`, CPU `0.8730 [0.6952, 1.0964]`, RSS `0.9981`.

## 4. Deterministic Callgrind Attribution (`w00.bz2`, 37 Wikidata Blocks, 19.80 MB)

| Arm | `Ir` vs `stock` | `Dr` | `Dw` | `D1mr` | `D1mw` | `DLmr` | `DLmw` | `Bcm` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `stock` (`324.84M Ir` in v1 / `317.95M` in v2) | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` |
| `spell` (`#3567 B3_movups`) | `-4.33%` | `+2.04%` | `+2.85%` | `-0.55%` | `+0.29%` | `+8.23%` | `+0.77%` | `+10.25%` |
| `project` (`#3503` relocation control) | **`-11.92%`** | **`-8.76%`** | **`-19.77%`** | **`-10.95%`** | **`-11.26%`** | `+0.39%` | `+0.58%` | `+9.45%` |
| `monoid_sd` (`v1`, `634.14M Ir`) | `+95.22%` | `+41.67%` | `-21.50%` | `-11.23%` | `-37.88%` | `-44.61%` | `-21.01%` | `+96.60%` |
| `monoid_sd_v2` (`v2`, `337.39M Ir`) | `+6.11%` | **`-14.81%`** | **`-38.24%`** | **`-12.12%`** | **`-33.49%`** | `-0.67%` | **`-7.67%`** | `+46.03%` |

### Mechanistic Explanation of the Obstruction

1. **What removing `buf.pre` actually saved (`v2` vs `stock`):** Eliminated `rle::find_runs_avx2` (`8.08M Ir`, `310K D1mr`) and `spell_evac_u32` (`12.47M Ir`), cut `__memcpy_avx_unaligned_erms` by `71.5%` (`25.38M -> 7.22M Ir`, `20.78M -> 1.95M Dw`), cut `__memset_avx2_unaligned_erms` by `88.8%` (`20.41M -> 2.28M Ir`), reduced total `Dw` by **`-38.24%`** and `D1mw` by **`-33.49%`**, and lowered Wikidata ×4 peak RSS by **`-11.5 MiB`** and Sys CPU by **`-5.1%`**.
2. **Why `monoid_sd_v2` still lost on API/CPU (`+9.9%` API / `+8.8%` CPU / `+46.0% Bcm`):**
   - In `v1`, failing to classify `LONG` words forced ~700 MB of repeated `LONG` occurrences through an inlined scalar byte loop (`monoid_project = 355.27M Ir`, `22.25M Dw` stack spills).
   - `v2` eliminated `88%` of `monoid_project` (`355.27M -> 41.13M Ir`) by classifying `LONG` words once and outlining `step_word_slow`.
   - However, **81.3% (`86.43M`) of Wikidata `u16` tour codes are 1-byte literals (`w < 256`)** interleaved unpredictably with 18.7% multi-byte/LONG words. Walking those 106.27M `u16` codes scalarly to track RLE1 still costs **`59.30M Ir`** (`41.13M monoid_project + 11.33M step_word_slow + 6.84M build_word_meta`) and **`597K Bcm`** (`29.5%` of all program branch mispredictions), compared to **`8.08M Ir` + `1.7K Bcm`** for AVX2 `rle::find_runs_avx2` plus `~36.3M Ir` of `memcpy`/`memset`.
3. **Actionable architectural lesson:**
   - Deferred direct-to-`dst` spelling saves massive write traffic (`-38% Dw`, `-33% D1mw`, `-11.5 MiB` RSS, `-5%` Sys), **but** cannot pay for a scalar per-code RLE1 walk over the `u16` code tape when 81.3% of codes are 1-byte literals. Any future deferred direct-spelling mechanism must either certify RLE1 edits **before** the tour (e.g., BWT-level interval certification, tracked independently in `#3481`) or vectorise code-tape RLE1 certification without per-code branching.
   - Independently, under verified quota-aligned `0-3` topology and exclusive heavy-lock windows, `#3503`'s `project` arm replicated a clean **`-7.0%` API (`0.9302` / `0.9287`), `-7.2%` CPU (`0.9260` / `0.9297`), `-13%..-18%` Sys, `-8 MiB` RSS, `-11.9% Ir`, `-19.8% Dw`** VM win over stock 0.5.31 across two independent 8-round grids (pending fresh independent review of `B5.md` and `runs.diff` before any physical i9 registration).

## 5. Reproduction

```sh
d=research/composition-probes/flat-outq-wide-spell-lifetime/monoid-direct
python3 -B "$d/test_measure.py"
python3 -B "$d/stage_monoid.py" build stock spell project monoid monoid_sd monoid_sd_v2
python3 -B "$d/stage_monoid.py" witness monoid_sd_v2
python3 -B "$d/verify_monoid.py" stock spell project monoid monoid_sd monoid_sd_v2
python3 -B "$d/stage_monoid.py" stage-lib monoid_sd
taskset -c 0-3 cargo test --release --locked --lib --features out-scratch-flat \
  --manifest-path target/monoid-direct/monoid_sd-lib/Cargo.toml -- --test-threads 2
python3 -B "$d/measure_monoid.py" collect --grid primary_v2 --cpus 0-3 --out target/grid1_v2.tsv
python3 -B "$d/measure_monoid.py" score target/grid1_v2.tsv
```
