# Post-`forward-anchor-lanes` `OpenCells` vs `Segmented` Route Crossover, `lanes::fits` Ceiling, and the `r/n < 1/64` Sparse-Gate Pathology

**Date:** 30 November 2026
**Base revision:** `db766881` (zero `src/` diff to `b1b3326b`)
**Claim:** `explore` (smooth zone, descriptive characterisation)
**Host:** 2-vCPU Intel Xeon @ 2.30 GHz (32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1`, pinned to CPU 0 (`taskset -c 0`), per-thread CPU time (`CLOCK_THREAD_CPUTIME_ID`) to eliminate shared-VM preemption noise.

## Questions tested cold

`src/open.rs`'s admission boundaries (`1/64 <= r/n < 0.10` outright, `0.10 <= r/n < 0.21` with `m <= min(256_000, 0.27 * n)` and `strips <= 16_384`, else `Segmented`) were calibrated on 27 November (`#1145`/`#1154`) against bidirectional `OpenCells`, before `#1274`, `#1294`, `#1328`, `#1312` (`forward-anchor-lanes`, currently pending promotion under `forward-emission-promote-decision`), and `#1703`.

1. Where does the `OpenCells` vs `Segmented` crossover sit once `#1312` (`forward-anchor-lanes`, `SLAB = 4 KiB`, `ANCHORS = 16`, `<= 80 KiB/w`) is active, in both `base` and `JCC-32B` builds (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), warm and L3-cold (64 MiB cache flush between arms)?
2. Can `forward-anchor-lanes` pull `text` (`11/12` blocks currently on `Segmented`'s `3.60 MiB` `T`-vector, source of `fallback-walk-footprint`'s multi-thread cliff) into `OpenCells` (`1.59..2.05 MiB` `edges`)? And where does `lanes::fits` (`src/open/lanes.rs:52`, bit-31 `TAG` cap `words - 1 <= (u32::MAX >> 1) >> bits`) actually stop engaging?
3. What sits below the inherited `1/64` sparse lower bound (`records * 64 >= n` in `src/cells_lazy.rs:29` and `src/open.rs:988`)—both on periodic blocks (`onebyte`, `pattern`, `period64`, `period1024`) and on adversarial non-periodic low-`r/n` blocks (`alt_runs`, `period32k`)?

## Method

- `probe.rs` decodes every run-route block (`n >= 65,536`) across 20 corpora (341 full blocks, including SHA-256-verified `wikidata.bz2` `82f65ace0731...` and pinned `v0.5.22` `text`) plus 4 adversarial sparse corpora, checking 100% byte- and CRC-exact parity between `Segmented` and `ForcedOpenCells` on every block.
- Four separate release binaries (`bidi-base`, `lanes-base`, `bidi-jcc`, `lanes-jcc`) interleave `Segmented` and `ForcedOpenCells` in alternating order (`AB`/`BA`) for 9 warm rounds and 5 L3-cold rounds (64 MiB flush before every arm), timing full worker block decode (`MTF/Runs + inverse BWT + RLE1 + CRC`) via `CLOCK_THREAD_CPUTIME_ID`.
- A separate instrumented copy recorded `Kernel`'s true deduplicated `lens.len()` (distinct from `census`'s undeduplicated `stats.words`), `wide`, `lanes_engaged`, `steps`, `rules`, `spirals`, `construct_ns`, and `walk_ns` (`open_diag.tsv`, `open_diag_adv.tsv`).
- Reproduce summary tables from the stored TSVs with `python3 analyse.py` (`table.txt`).

## Primary findings

### 1. `forward-anchor-lanes` shifts the 1T crossover from `m/n ≈ 0.21` to `m/n ≈ 0.29–0.30` and clears Wikidata's negative-margin tail

- **Wikidata dense tail (`m/n = 0.202..0.257`, 20 blocks):** Under shipped bidirectional `OpenCells`, `bidi-jcc` was slower than `Segmented` on 14/20 blocks (`agg = 1.0452`, `bidi-base = 1.0596`); those blocks stayed in `OpenCells` only to avoid spilling `Segmented` RSS. With `forward-anchor-lanes`, **20/20** flip faster than `Segmented` in `lanes-jcc` (`agg = 0.9007`, `-13.8%` vs `bidi-jcc`; `lanes-base = 0.9619`, 14/20 faster).
- **Intermediate structured ladder (`m/n = 0.14..0.45`, `lanes_engaged = 100%`):**
  - `mix_25` (`r/n = 0.192, m/n = 0.218`): warm `lanes-jcc` `0.8076` (vs `bidi-jcc` `0.9445`); L3-cold `0.7539` (vs `0.8857`).
  - `csv_mid` (`r/n = 0.194, m/n = 0.231`): warm `lanes-jcc` `0.8790` (vs `0.9990`); L3-cold `0.8219` (vs `0.9783`).
  - `padded4k` (`r/n = 0.246, m/n = 0.266`, currently rejected at `r/n >= 0.21`): warm `lanes-jcc` `0.8999`, L3-cold `0.9623`.
  - `mix_30` (`r/n = 0.265, m/n = 0.291`, currently rejected): warm `lanes-jcc` `0.9979` (vs `bidi-jcc` `1.1449`); L3-cold `0.9681` (vs `1.1395`), with `edges = 1.05 MiB` (`0.29x` of `Segmented`'s `3.60 MiB` `T`-vector).
  - `mix_35` (`r/n = 0.339, m/n = 0.364`): already `1.1524` warm / `1.1831` cold in `lanes-jcc`.

### 2. Falsified: `forward-anchor-lanes` cannot rescue `text` from `Segmented`'s multi-thread cliff—even though `lanes::walk` engages on 15/15 `text` blocks

- **Deduplication keeps `lanes::fits` true across all `bits <= 19` blocks:** `census.tsv`'s undeduplicated `stats.words` (`5,465..8,594` on `text`) would exceed the `bits = 19` bit-31 ceiling (`4,096`), but `Dictionary` deduplication shrinks `self.lens.len()` by `~2.5x` to `2,287..3,613`. Consequently **`wide = 0` on 341/341 blocks**, and `lanes::walk` engages on `233/233` `wikidata`, `15/15` `text`, `7/7` `src_rs`, and `4/4` `py_src` blocks (cutting `ForcedOpenCells` by `-18..20%` vs `bidi`). Only `bits = 20` blocks (`m > 524,288`, ceiling `2,048` deduplicated words) miss `lanes::fits`: `docs_md` (`3/14` engage, `lens_len = 2,068..2,519`) and `elf` (`10/13` engage).
- **Yet `OpenCells(lanes)` still loses by `+56..63%` on `text` and `src_rs`:** `text` (`lanes-jcc` `1.5559` warm / `1.6285` cold; `lanes-base` `1.6260` / `1.7173`), `src_rs` (`1.5673` / `1.6220`).
- **Two structural causes:**
  1. On prose/code, length-`2..16` runs inflate `m/r` to `2.4–2.7x` (vs `1.15–1.25x` on structured JSON/Wikidata), so even the 7/15 `text` blocks inside `OPEN_BAND` (`r/n = 0.164..0.203`) have `m/n = 0.441..0.488`—far past the `0.30` crossover—and all 7/7 are refused by `within_cap`.
  2. Stage split on `text` (`open_diag.tsv`): `construct` (`68.06 ms`, `48.2%`) and `walk` (`73.21 ms`, `51.8%`) each approach `Segmented`'s entire 15-block decode (`82.47 ms`). Neither a walk-only nor a construction-only improvement can invert `text` at 1T; `fallback-walk-footprint` stays a `Segmented`/scheduling problem.

### 3. Below `r/n < 1/64`: 6x periodic speedup vs a 3.6x two-node alternating-spiral pathology

- Periodic and constant blocks sit at `r/n ≈ 1/127 = 0.00788 < 1/64` and are rejected by `OpenCells` into `Segmented` (`3.60 MiB` `T`-vector), whereas `OpenCells` (`m = 1..2`, `edges = 4..8 B`) decodes them much faster (`lanes-jcc` warm / L3-cold):
  - `pattern` (period 7, 17 blks): **`0.1697` / `0.1606`** (`5.9–6.2x` faster; `5.81` vs `34.25 ms` warm)
  - `period1024` (5 blks): **`0.1747` / `0.1756`** (`5.7x` faster)
  - `period64` (5 blks): **`0.2949` / `0.2265`** (`3.4–4.4x` faster)
  - `onebyte` (15 MB): **`0.8412` / `0.8201`** (`-16..-18%`, remainder is RLE1+CRC)
- **Why `records * 64 >= n` cannot simply be deleted:** On adversarial `alt_runs` (`"ab"^{400..1200} + "cd"^{400..1200} + ...`, `r/n = 0.00865`, `m = 544`, `strips = 456`), even with `spirals = true`, `src/open/endpoint.rs` takes **`254,848–266,663` elimination steps and creates `248,497–260,217` rules** (`construct = 13.0–14.5 ms`, `walk = 0.38 ms`), running **`2.94–3.64x` slower** than `Segmented` (`4.01 ms`).
- **Mechanism:** `endpoint.rs`'s spiral contraction handles only a single self-intersecting node (`ax == bx`), not a 2-node alternating cycle (`'a' <-> 'b'` chipping one row per step -> `O(n)` rules). Any future relaxation of `r/n < 1/64` to capture the 6x periodic speedup must either restrict admission to near-periodic blocks (e.g., `m <= 64`, or a rule/step bailout back to `Segmented`) or contract 2-node alternating spirals.

## Caveats

- All timings are 1T VM (`CLOCK_THREAD_CPUTIME_ID` on Xeon @ 2.30 GHz); `JCC-32B` ratios transfer to i9 at `~0.45x` for ALU work and `~1.85x` for MLP walk work (`DECODER.md`), so i9 `lanes` could sit slightly past `m/n = 0.30`, but `text` (`1.56x` warm, `1.63x` cold) is far beyond transfer uncertainty.
- `open_diag.tsv` and `open_diag_adv.tsv` come from single-pass instrumented builds for exact internal counters (`lens_len`, `steps`, `rules`, `lanes_engaged`) and rough stage shares; all `Open/Segmented` ratios come from the uninstrumented 4-profile alternating paired binaries (`cpu_warm.tsv`, `cpu_cold.tsv`, `cpu_warm_adv.tsv`).
