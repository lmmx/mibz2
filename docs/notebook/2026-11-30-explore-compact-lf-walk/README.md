# L2 spatial prefetching, hidden `PREFETCHT0` L3 misses, and byte-free compact LF tables on concurrent `Segmented` walks

*Explore pass (smooth zone), 30 November 2026. Primary evidence: `src/bwt.rs`, `src/rle.rs`, `src/runs.rs`, physical i9 PMU bundles `origin/evidence 93df8c47` (`text-walk-l3`) and `60b963b4` (`text-walk-snoop`), and the exact pinned `v0.5.22` (`88178376434f`) `ab gen 16` corpora (`text.bz2` sha256 `2329ab0e69c0b109a26afcbe9ed59b227ceb1a8eeadf9e7a2b44571f21f5ee01`, 55,563,809 B, 52 blocks).*

## Summary

Three cold questions were tested on the exact `text.bz2` blocks that exhibit the i9 8-worker concurrency cliff (`fallback-walk-footprint`):

1. **Why `60b963b4` (`text-walk-snoop`) counts `l2_miss = 1.43 / output byte` when `text.bz2` has only `0.8359` BWT rows per output byte.**
   In a Comet Lake-S cache simulator (32 KiB 8-way L1d, 256 KiB 4-way L2, 20 MiB 16-way L3, 4 KiB page-hashed) fed the exact `room_segments::<32, PF_L1, true>` access stream of `text.bz2`:
   - Without L2 adjacent-line (128 B pair) spatial prefetching: walk L2 misses are `0.8837 / step × 0.8359 = 0.739 / output byte`.
   - With Comet Lake's 128 B L2 spatial prefetcher enabled: walk L2 misses double to `1.7738 / step` (`0.8970` demand/SW-prefetch + `0.8768` spatial sibling, **95.2% of spatial prefetches evicted unused**), or **`1.483 / output byte`**, matching `60b963b4`'s physical i9 `1.429–1.436 / B` (and explaining its drop to `1.397 / B` at `8-32` on 10 cores as the L2 prefetcher throttles under SuperQueue saturation). At `W = 8`, 128 B spatial prefetching nearly doubles walk L3 misses (`0.220 → 0.408 / step`, `+85%`).
2. **Hidden `PREFETCHT0` L3 misses and why `SegScratch` is not the L3 driver.**
   Because `60b963b4`'s `LLC-load-misses` (`0.0285 → 0.0402 / B`) and `offcore_ddr` (`0.0723 → 0.0824 / B`) exclude the 94.3% `PREFETCHT0` stream, `NOT-L3` and `IN-CORE` never observed walk L3 misses. In the 20 MiB 16-way L3 simulation (`u32` `tt = 3.43 MiB/w` + `s.bufs = 3.26 MiB/w`, `spatial = ON`), total walk L3 misses jump **`2.30×`** across the `60b963b4` concurrency ladder:
   - `W = 6`: `0.1912 / step` (`11.0%` of L2 misses; `10.2 B/B` DRAM read)
   - `W = 7`: `0.3117 / step` (`18.0%`; `1.63×` W=6)
   - `W = 8`: `0.4406 / step` (`25.4%`; `2.30×` W=6; `23.6 B/B` DRAM read)
   Shrinking `SegScratch` from `3.26 MiB` (`512 × Vec`) to a `1.0 MiB` flat arena cuts `W = 8` walk L3 misses by only **`-1.1%`** (`0.4406 → 0.4360 / step`), confirming that `tt` footprint (`W × 3.43 MiB`) amplified by 128 B spatial prefetching—not `SegScratch`—drives the cliff.
3. **Byte-free compact LF tables (`L[i] = F[LF(i)]`): huge L3 cut, but falsified as an always-on replacement by 1W `F[row]` overhead.**
   Since every backward LF step satisfies `L[i] = F[LF(i)]` and `n <= 900,000 < 2^20`, the inline byte in `TVector` (`u32`, `4.00 B/row`, `3.43 MiB/blk`) can be omitted in favour of **`u24`** (`3.00 B/row`, `2.57 MiB/blk`, `-25%`, bit 23 = `START`, overlapping 4 B stores) or **`u21`** (`3-in-u64`, `2.67 B/row`, `2.29 MiB/blk`, `-33.3%`, 0% 64 B splits), recovering bytes from a `7.87 KiB` L1d-resident coarse `F` table (`S = 256` rows/chunk: **97.23%** pure-chunk hits on `text`, **92.77%** on `random`).
   - Both `u24` and `u21` pass **84/84 blocks bit-exact** (`52/52 text`, `16/16 random`, `16/16 records`).
   - At `W = 8` on the 20 MiB L3, `u24` cuts walk L3 misses **`-55.5%`** (`0.4406 → 0.1961 / step`, matching `u32` at `W = 6`!) and `u21` cuts them **`-71.7%`** (`0.1246 / step`; even `W = 9` matches `u32` at `W = 6`).
   - **Falsification / 1W cost check:** on 1-worker L3-hot `CLOCK_THREAD_CPUTIME_ID` (8×900k blocks, median of 7 interleaved rounds), `build_u24` (`0.91–1.05×`) and `build_u21` (`0.69–0.96×`, `-30%` on Column!) are fast, **but** the 32-lane walk slows **`1.254×`** (`u24`, total `1.199×`) and **`1.567×`** (`u21`, total `1.401×`) on `text` (`1.44×` / `1.83×` on `random`). Moving `F[row]` out of the 32-lane loop to flush time (`u24d`, `TILE = 64`) gives identical time (`1.256×`), proving the `F[row]` boundary-branch + extra L1d load dominates 1W cost. Compared against a zero-1W-overhead walk concurrency cap (`C = 6`, already `-10%..-20%` wall on `60b963b4`), concurrency-gated `u24` has at most a `~8 / (6 × 1.20) = 1.11×` ceiling unless `F[row]` becomes branchless and much cheaper.

4. **Bonus attribution (`explore-walk-footprint-cachegrind`'s unexplained `8.6 B/B` `out` reads).**
   On `text.bz2` (`52/52` `takes_runs`, `52/52` `shift > 0`, `1,358,567` RLE1 runs), `find_runs_avx2` (`src/rle.rs:352-375`) issues four overlapping 32 B loads (`128 B`) per iteration and restarts at `j + 5` on every run, reading **`4.71 B/B`** alone; adding `shift > 0` `copy_within` (`+0.84`), expansion `copy_within` (`+0.70`), tiled `crc32` (`+1.00`), and reader copy-out (`+1.00`) yields **`8.25 B/B`** on `parallel.rs:1398` (`out`), explaining DHAT's `~8.6 B/B`. On `random`, `Segmented::invert_in_place` reuses `ll` as `out`, so DHAT charges `find_runs_avx2`'s `4.00 B/B` to `ll` rather than `parallel.rs:1398`.

## Reproducibility

```bash
# 1. Verify and audit physical i9 PMU bundles
python3 docs/notebook/2026-11-30-explore-compact-lf-walk/audit_pmu.py

# 2. Generate exact pinned v0.5.22 corpora and compile libmibz2
RUSTUP_TOOLCHAIN=stable cargo build --release --example ab --lib
mkdir -p target/explore-corpora
./target/release/examples/ab gen target/explore-corpora 16

# 3. Run deterministic census + Comet Lake cache simulator (output saved in probe_out.txt)
RUSTUP_TOOLCHAIN=stable rustc --edition 2021 -O -L target/release/deps \
  --extern mibz2=target/release/libmibz2.rlib \
  docs/notebook/2026-11-30-explore-compact-lf-walk/probe.rs -o target/explore-probe
./target/explore-probe target/explore-corpora

# 4. Run 84-block bit-exact parity + 1W thread-CPU probe (output saved in bench_1w_out.txt)
RUSTUP_TOOLCHAIN=stable rustc --edition 2021 -O -L target/release/deps \
  --extern mibz2=target/release/libmibz2.rlib \
  docs/notebook/2026-11-30-explore-compact-lf-walk/bench_1w.rs -o target/explore-bench1w
./target/explore-bench1w target/explore-corpora
```

## Key Tables

### 1. Physical i9 PMU audit (`93df8c47` & `60b963b4`, SHA-256 verified)

| Bundle / cell | Wall (ms) | Conc | GHz | `L1m/B` | `l2m/B` | `rfo/B` | `ddr/B` | `LLCm/B` | `lat` (cyc) | `L2 BW` (GB/s) | `LLCm/ddr` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `60b963b4` `6-24` @ 8c | 54.50 | 6.25 | 4.880 | 1.230 | 1.436 | 0.099 | 0.0723 | 0.0295 | 252 | 93.7 | 40.8% |
| `60b963b4` `6-24` @ 10c | 54.55 | 6.25 | 4.885 | 1.229 | 1.429 | 0.099 | 0.0723 | 0.0285 | 259 | 93.2 | 39.4% |
| `60b963b4` `8-32` @ 8c | 60.80 | 7.10 | 4.881 | 1.248 | 1.433 | 0.112 | 0.0821 | 0.0398 | 335 | 83.8 | 48.5% |
| `60b963b4` `8-32` @ 10c | 68.60 | 8.11 | 4.879 | 1.257 | 1.397 | 0.116 | 0.0824 | 0.0402 | 376 | 72.4 | 48.8% |

### 2. Comet Lake 20 MiB 16-way L3 multi-walker simulation (`text.bz2`, `spatial = ON`, `s.bufs = 3.26 MiB/w`)

Walk L3 misses per step (`L3 misses / L2 misses`):

| `W` | `u32` (4.00 B, 3.43 MiB/w) | `u24` (3.00 B, 2.57 MiB/w) | `u21` (2.67 B, 2.29 MiB/w) | `u20` (2.50 B, 2.15 MiB/w) |
|---:|---:|---:|---:|---:|
| 1 | 0.0176 (1.0%) | 0.0152 (0.9%) | 0.0148 (0.9%) | 0.0146 (0.8%) |
| 4 | 0.0377 (2.2%) | 0.0163 (0.9%) | 0.0155 (0.9%) | 0.0153 (0.9%) |
| 5 | 0.0912 (5.3%) | 0.0265 (1.5%) | 0.0191 (1.1%) | 0.0174 (1.0%) |
| 6 | 0.1912 (11.0%) | 0.0557 (3.2%) | 0.0360 (2.2%) | 0.0312 (1.9%) |
| 7 | 0.3117 (18.0%) | 0.1097 (6.4%) | 0.0648 (3.9%) | 0.0513 (3.1%) |
| 8 | **0.4406 (25.4%)** | **0.1961 (11.4%)** | **0.1246 (7.5%)** | **0.0958 (5.7%)** |
| 9 | 0.5554 (32.0%) | 0.2928 (16.9%) | 0.1959 (11.7%) | 0.1562 (9.3%) |
| 10 | 0.6489 (37.4%) | 0.3823 (22.1%) | 0.2742 (16.4%) | 0.2273 (13.5%) |

### 3. 1-worker L3-hot build + 32-lane walk thread-CPU (`bench_1w.rs`, 8×900k blocks, median of 7, Haswell VM)

| Corpus | `u32` build / walk / tot | `u24` build / walk / tot | `u24d` walk / tot | `u21` build / walk / tot |
|---|---:|---:|---:|---:|
| `text.bz2` | 12.54 / 33.47 / 46.01 ms | 1.053× / 1.254× / 1.199× | 1.256× / 1.201× | 0.957× / 1.567× / 1.401× |
| `random.bz2` | 9.63 / 34.59 / 44.22 ms | 0.941× / 1.440× / 1.331× | 1.461× / 1.348× | 0.709× / 1.832× / 1.587× |
| `records.bz2` | 9.77 / 33.82 / 43.59 ms | 0.913× / 1.428× / 1.312× | 1.429× / 1.313× | 0.686× / 1.816× / 1.562× |

## Caveats

- Cache simulator uses LRU replacement, fixed 4 KiB page hashing, and synthetic `spatial = ON` (always prefetch `line ^ 1` on L2 miss without modeling SuperQueue throttling); Comet Lake uses adaptive pseudo-LRU L3 and dynamic prefetcher throttling.
- 1W thread-CPU timings were taken on a shared 2-vCPU Haswell Xeon VM (45 MiB L3, so L3-hot); they establish direction and isolate the `F[row]` penalty, not i9 wall timings.
- `build_u24`/`build_u21` benchmarked the Column (`ll`) builder rather than an AVX2 `runs::fill` builder.
