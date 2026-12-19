# `10t_par_fused` (`par-fused` feature): Parallel Scan + L1-Tiled Fused `spell_settle` + Recycled Worker Buffers

*Investigation `decoder-composition--par-fused-10t` (owner direction, 19 December 2026; cost planner rank 1 `#3759`, `docs/journal/2026-12-19-cost-planner.md` Step 0 and rank 1). Research feature `par-fused` (off by default); zero edits to default production behaviour or `src/lib.rs` / `src/parallel.rs` / `src/read.rs` / `src/placed/` / `src/whole.rs`.*

## 1. Frozen Pre-Measurement Prediction (`research/cost-map/plan.py` at `7d1b5da3`)

Recorded **before** any i9 measurement (exact JSON in [`prediction.json`](prediction.json)).

On **Wikidata ×4** (`838,800,784 B` decoded, `47,419,732 B` compressed, `1,724` blocks / `932` Open blocks, SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`), physical Intel Core i9-10900K (10 physical cores, unpinned):

| Mode | Build | Predicted Wall (`ms`) | Predicted Throughput (`GB/s`) | Active CPU (`ms`) | Binding Station & `κ` |
|---|---|---:|---:|---:|---|
| `10t_stream` (baseline) | `default` | `149.07` [`148.84, 149.61`] *(measured `149.16`)* | `5.62` | `1,039.11` | `scanner (1 core)`, `κ = 0.000` |
| `10t_direct` (baseline) | `default` | `193.56` [`192.35, 194.60`] | `4.33` | `1,483.51` | `all_cores (10)`, `κ = 0.130` |
| **`10t_par_fused` (new)** | `default` | **`105.81` ideal – `110.04` [`109.21, 110.82`]** *(1.04× tail)* | **`7.62 – 7.93`** | **`1,058.08`** | **`all_cores (10)`, `κ = 0.104`** |
| `10t_stream` (baseline) | `jcc32` | `149.38` [`149.08, 149.76`] | `5.62` | `1,040.43` | `scanner (1 core)`, `κ = 0.000` |
| `10t_direct` (baseline) | `jcc32` | `191.35` [`190.29, 192.65`] | `4.38` | `1,487.37` | `all_cores (10)`, `κ = 0.129` |
| **`10t_par_fused` (new)** | `jcc32` | **`106.06` ideal – `110.30` [`109.66, 111.24`]** *(1.04× tail)* | **`7.60 – 7.91`** | **`1,060.58`** | **`all_cores (10)`, `κ = 0.104`** |

### Predicted Per-Stage Active CPU (`default`, Wikidata ×4)

| Stage | Predicted CPU (`ms`) | Unit Price (`ns/unit`) | Source Mode in Planner |
|---|---:|---:|---|
| `magic_scan` | `23.93` | `0.0285 / out_byte` | `10t_direct` (`#3718`) |
| `huffman_scan` | `142.42` | `1.4254 / huff_sym` | `10t_direct` (`#3718`) |
| `mtf_rle2` | `122.78` | `1.8800 / mtf_run` | `10t_stream` (`#3718`) |
| `pass1` | `122.29` | `1.8725 / mtf_run` | `10t_stream` (`#3718`) |
| `induction` | `189.05` | `17.707 / step` (`34.86` + `115.97` + `38.22`) | `10t_stream` (`#3718`) |
| `wiring` | `48.09` | `0.4525 / row` | `10t_stream` (`#3718`) |
| `chase_or_walk` | `147.74` | `1.3903 / row` | `10t_stream` (`#3718`) |
| `spell_settle` | `231.66` | `2.1799 / row` | `10t_stream` (`#3718`) |
| `rle1` | `0.56` | `0.0007 / out_byte` | `10t_stream` (`#3718`) |
| `crc` | `0.10` | `0.0001 / out_byte` | `10t_stream` (`#3718`) |
| `fallback_bwt` | `0.89` | `0.0011 / out_byte` | `10t_stream` (`#3718`) |
| `other_overhead` | `28.60` | `0.0341 / out_byte` | `10t_stream` active cycles |
| **Total active CPU** | **`1,058.08`** | — | Ideal `105.81 ms`, 1.04× `110.04 ms` |

## 2. Implementation & Overlap Coordination

- **Code:** `src/pooled/par_fused.rs` (`#![forbid(unsafe_code)]`, zero new or changed `unsafe`, B5 trivially preserved) + feature-gated wiring in `src/pooled.rs` + `par-fused = []` in `Cargo.toml`.
- **Real API surface:**
  - `mibz2::pooled::par_fused::decode_into(data, threads, sink)` (ordered streaming delivery into recycled buffers with all `threads` cores participating, including the calling thread).
  - `mibz2::BzReader::parallel_in_memory` (`Read` + `BufRead::fill_buf` lending) routes through `par_fused::Lent` automatically when `--features par-fused` is enabled (9 background workers + calling thread = 10 active cores on the i9, zero edits to `src/read.rs`).
- **Why this closes the gap over shipped `src/pooled.rs` (`6.66 GB/s`, `125.9 ms` in `0.5.33` release-in-memory):**
  1. **10 active cores instead of 9:** calling thread participates in parallel `magic_scan` (stripe 0) AND cooperatively decodes whenever the ordered chain frontier block is in flight, rather than sleeping on a condvar while 9 workers run (`1,058 / 9 = 117.6 ms` → `1,058 / 10 = 105.8 ms`).
  2. **`POOLED_FROM = 64 KiB` LIFO recycling:** buffer is popped inside `decode_owned`'s `take(n, syms)` callback only when `n >= 64 KiB`, with initial capacity `n + n / 16 + 64` and preserved `len`. The 792 tiny runt blocks on Wikidata ×4 never truncate hot ~900 KiB pooled buffers, keeping `pass1`'s `out.resize(n + 16, 0)` zero-fill free (matching `10t_stream`).
  3. **Targeted condvars + bounded ready memory:** `front_cv` wakes only on the awaited frontier block; `work_cv` wakes only when workers are throttled; `READY_BYTE_CAP = 32 MiB` with `floor = cores + 4` and `MAX_POOLED_CAP = 4 MiB` keep L3 pressure bounded without starving active decoders.
  4. **Exact streaming fallback:** on any refusal (false magic on chain, gap, error, level mismatch, trailing bytes, `> MAX_BLOCKS`, panic), workers halt cleanly and `StreamDecoder` completes from `delivered` bytes onward without allocating a whole-file `Vec<u8>`.
- **Zero overlap with live holds / open PRs:**
  - `cpu-identity-free-dispatch` (`#3714`, live hold on `src/parallel.rs`, `src/lib.rs`, `src/read.rs`): **untouched**.
  - `single-thread-fused-settle` (rank 2, `src/lib.rs`): **untouched**.
  - `parallel-bitstream-scan-capability` (`done`): reused via `pooled::find_blocks` / `last_probe` / `read48` / `header_level` (`--draws-on`), zero duplication.
  - `contiguous-large-output` (`#3628`, `src/placed/contiguous/budget.rs`, `src/demand_zero.rs`) and `whole-output-provisioning` (`#3709`, `src/whole.rs`): **untouched**.

## 3. Frozen i9 A/B + Stage-Counter Recipe (`bench-par-fused-i9`)

- **Command:** `just bench-par-fused-i9` / `just submit bench-par-fused-i9` (`expect=25m`).
- **Dry-run validator:** `just validate-bench-par-fused-i9`.
- **Arms (all on Wikidata ×4, 10 threads unpinned, `default` and `jcc32` builds):**
  1. `10t_stream`: unmodified `master` `StreamDecoder::new(10, 40, Kernels::detect())` reading blocks through `read_block(spent)`.
  2. `10t_direct`: unmodified `master` `decode_parallel(&data, 10)` (direct contiguous route).
  3. `10t_par_fused`: candidate `--features par-fused` `pooled::par_fused::decode_into(&data, 10, sink)` (same delivery contract as `10t_stream`, 10 active cores).
  4. `10t_par_fused_inmem`: candidate `--features par-fused` `BzReader::parallel_in_memory(Arc::from(data), 10)` drained via `BufRead::fill_buf` (real public `BufRead` API, verifying the lending path matches `decode_into`).
- **Protocol:**
  - **Part A (Unmodified paired A/B wall/CPU/RSS):** 12 interleaved rotated rounds (Williams-balanced order per round across all 4 arms) on unmodified release binaries (`master` for `10t_stream`/`10t_direct`, candidate `--features par-fused` for `10t_par_fused`/`10t_par_fused_inmem`), recording wall time, process user+sys CPU, minor page faults, and peak RSS. Byte count and SHA-256 verified on every arm before timing.
  - **Part B (Per-stage hardware counters + whole-process `perf stat`):** 7 repetitions per mode (`10t_stream`, `10t_direct`, `10t_par_fused`) using `#3718`'s runtime PMU discovery (`discover_pmu.py`, zero CPU-model checks) and `perf_event_open` stage brackets (`magic_scan`, `huffman_scan`, `mtf_rle2`, `pass1`, `induction`, `wiring`, `chase_or_walk`, `spell_settle`, `rle1`, `crc`, `fallback_bwt`, `other_overhead`), plus unmodified whole-process `perf stat` accounting check.

## 4. Frozen Readback & Re-Prediction Rule (`readback_plan.py`)

On bundle return:
1. Verify bundle SHA-256, exact decoded SHA-256 parity across all arms, and `stage_sum / decode_only` accounting.
2. Compare measured `10t_par_fused` wall (`default` & `jcc32`) against `prediction.json` (`105.81–110.04 ms`, `7.62–7.93 GB/s`, ratio `0.738×` vs `10t_stream`).
3. **2-point diagnostic trigger:** if `|measured_ratio - predicted_ratio| > 0.02` (or wall misses `[105.8, 110.0] ms` by >2%), decompose the residual by stage (`measured_stage_ms - predicted_stage_ms`) and tail factor (`measured_eff - 1.04`) to pinpoint the missing count or price.
4. **Re-predict worker levers under measured `10t_par_fused` (`κ = eff / 10`):** run `research/cost-map/plan.py` anchored to the measured `10t_par_fused` stage prices and tail factor to re-predict:
   - `V6b` (`elimination=V6_in_ctx`, `elim_construct=V6b`) and `V6c` ceiling;
   - `P6` and `T5` inside `spell_settle`;
   - `pass1` zero-fill removal (`−23%` of `pass1`);
   - Combined stack (`V6b + P6 + pass1 zero-fill removal`).

## 5. Formal i9 Readback (`run-20261219T211146Z`)

- **Attempt:** `bench-par-fused-i9/20261219T211141Z-a736fc3105f0` (pin `a736fc3105f045d0b902542cc90d775846b7c2d4`, baseline `7d1b5da3a4ac40c2c67e3f6b7d0bd2705d2891ed`, PR `#3762`, i9-10900K `powersave`, `Cpus_allowed_list: 0-19`).
- **Evidence bundle:** `origin/evidence` commit `fb1a3524d573d11164a16eabcf87e7c077841068`, `par-fused-i9/run-20261219T211146Z.tar.gz`, SHA-256 `a444164d1f63ccce8b68364a63d384d548bb9f1b29d30cffa5352bc143bb567e` (verified against `.sha256` sidecar and receipt `evidence.json`).
- **Offline `readback_plan.py` reproduction:** `python3 research/composition-probes/par-fused-10t/readback_plan.py <bundle>` reproduces `report.md`, `summary.tsv`, and `outcome.txt` byte-for-byte.
- **Exactness:** 10/10 build × mode pre-timing exactness checks plus reference `10t_stream` base produce identical 838,800,784-byte output SHA-256 `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`; all 120 timed A/B rows (`12 rounds × 5 modes × 2 builds`) emit `838,800,784` bytes.
- **Stage accounting (`stage_cyc / decode_only_perf_stat`):**
  - `default`: `10t_par_fused` `1.0236` (`5.294B / 5.172B`), `10t_stream` `1.0074`, `10t_direct` `1.0449`.
  - `jcc32`: `10t_par_fused` `1.0077` (`5.288B / 5.248B`), `10t_stream` `0.9604`, `10t_direct` `1.0406`.

### Paired A/B Results on Wikidata ×4 (10T unpinned, 12 interleaved rounds)

| Build | Mode | Wall med (ms) | Wall min (ms) | GB/s (med) | CPU (ms) | Sys (ms) | minflt | RSS (MiB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `default` | `10t_stream` | 150.13 | 149.39 | 5.59 | 1040.0 | 30.0 | 13,205 | 98.8 |
| `default` | `10t_direct` | 182.53 | 178.63 | 4.60 | 1410.0 | 280.0 | 218,351 | 899.8 |
| `default` | `10t_inmem` | 124.45 | 123.05 | 6.74 | 1060.0 | 20.0 | 12,331 | 140.3 |
| `default` | **`10t_par_fused`** | **109.08** | **108.52** | **7.69** | 1050.0 | 20.0 | 10,003 | **86.2** |
| `default` | **`10t_par_fused_inmem`** | **113.03** | **112.48** | **7.42** | 1060.0 | 20.0 | 10,143 | 131.7 |
| `jcc32` | `10t_stream` | 150.83 | 149.91 | 5.56 | 1040.0 | 25.0 | 13,179 | 98.1 |
| `jcc32` | `10t_direct` | 181.80 | 175.52 | 4.61 | 1420.0 | 270.0 | 218,501 | 900.5 |
| `jcc32` | `10t_inmem` | 124.21 | 123.20 | 6.75 | 1060.0 | 30.0 | 12,327 | 140.2 |
| `jcc32` | **`10t_par_fused`** | **109.46** | **108.95** | **7.66** | 1060.0 | 20.0 | 9,896 | **85.4** |
| `jcc32` | **`10t_par_fused_inmem`** | **113.71** | **112.95** | **7.38** | 1065.0 | 20.0 | 9,969 | 131.2 |

### Paired Geometric-Mean Ratios (`[95% t-CI]`, `N = 12`)

| Comparison | `default` wall ratio | `default` CPU / RSS | `jcc32` wall ratio | `jcc32` CPU / RSS |
|---|---|---|---|---|
| `10t_par_fused` vs `10t_stream` | **0.7232** `[0.7164, 0.7301]` | 1.0096 / **0.8716** | **0.7264** `[0.7204, 0.7325]` | 1.0096 / **0.8675** |
| `10t_par_fused` vs `10t_direct` | **0.5966** `[0.5912, 0.6021]` | 0.7447 / **0.0958** | **0.6065** `[0.5997, 0.6134]` | 0.7456 / **0.0949** |
| `10t_par_fused` vs `10t_inmem` | **0.8790** `[0.8754, 0.8827]` | 0.9906 / **0.6156** | **0.8838** `[0.8764, 0.8913]` | 0.9953 / **0.6099** |
| `10t_par_fused_inmem` vs `10t_stream` | **0.7542** `[0.7413, 0.7673]` | 1.0192 / 1.3276 | **0.7588** `[0.7509, 0.7668]` | 1.0192 / 1.3368 |
| `10t_par_fused_inmem` vs `10t_inmem` | **0.9167** `[0.9036, 0.9300]` | 1.0000 / **0.9393** | **0.9232** `[0.9117, 0.9349]` | 1.0047 / **0.9365** |

### Verdict vs Frozen Prediction (`plan.py`)

- **`default`:** predicted `105.81–110.04 ms` (`7.62–7.93 GB/s`, ratio `0.7382×`); measured **`109.08 ms`** (**`7.69 GB/s`**, ratio **`0.7266×`**, `eff = 1.0088`, `κ = 0.1009`). Error `-0.87%` vs 1.04× wall (`-1.16 pp` on ratio) → **`MATCH_WITHIN_2PP`**.
- **`jcc32`:** predicted `106.06–110.30 ms` (`7.60–7.91 GB/s`, ratio `0.7384×`); measured **`109.46 ms`** (**`7.66 GB/s`**, ratio **`0.7257×`**, `eff = 1.0134`, `κ = 0.1013`). Error `-0.76%` vs 1.04× wall (`-1.27 pp` on ratio) → **`MATCH_WITHIN_2PP`**.
- **Top stage residuals (`default`, measured − predicted CPU):** `other_overhead` `-15.81 ms`, `pass1` `+11.34 ms`, `spell_settle` `+10.05 ms`, `wiring` `+7.23 ms`, `mtf_rle2` `+6.31 ms`, `chase_or_walk` `+4.55 ms`, offset by tighter tail/sync factor (`eff = 1.009` vs `1.040`, `-3.37 ms` wall). `jcc32` shows the same pattern (`other_overhead` `-15.88 ms`, `pass1` `+12.86 ms`, `spell_settle` `+10.38 ms`, `eff = 1.013`).

### Re-Predicted Worker Levers Under Measured `10t_par_fused` (`κ = 0.101`)

Because `10t_par_fused` removes the serial scanner bottleneck (`κ` moves from `0` in `10t_stream` to `0.101`), worker-side improvements now translate directly into 10-core wall time:

| Lever | `default` Pred (ms / GB/s) | `default` Δ wall | `jcc32` Pred (ms / GB/s) | `jcc32` Δ wall |
|---|---|---|---|---|
| `V6b` (direct link stores) | 107.40 ms / **7.81 GB/s** | -1.68 ms (-1.54%) | 107.77 ms / **7.78 GB/s** | -1.69 ms (-1.55%) |
| `V6c` (V6b + hoisted asserts ceiling) | 106.55 ms / **7.87 GB/s** | -2.53 ms (-2.32%) | 106.91 ms / **7.85 GB/s** | -2.55 ms (-2.33%) |
| `P6` (2× in-loop + AVX2 LONG in `spell_settle`) | 106.53 ms / **7.87 GB/s** | -2.56 ms (-2.34%) | 107.58 ms / **7.80 GB/s** | -1.88 ms (-1.72%) |
| `T5` (outlined LONG + AVX2 in `spell_settle`) | 107.46 ms / **7.81 GB/s** | -1.62 ms (-1.49%) | 107.70 ms / **7.79 GB/s** | -1.76 ms (-1.61%) |
| `pass1` zero-fill removal (-23% `pass1`) | 105.98 ms / **7.91 GB/s** | -3.10 ms (-2.84%) | 106.28 ms / **7.89 GB/s** | -3.18 ms (-2.90%) |
| Combined `V6b + P6 + pass1 zero-fill` | 101.74 ms / **8.24 GB/s** | -7.34 ms (-6.73%) | 102.71 ms / **8.17 GB/s** | -6.75 ms (-6.17%) |
| Combined `V6c + P6 + pass1 zero-fill` | 100.90 ms / **8.31 GB/s** | -8.18 ms (-7.50%) | 101.86 ms / **8.24 GB/s** | -7.60 ms (-6.95%) |

### Next Step

Establish production breadth per `docs/team/PERFORMANCE-POLICY.md` across `text`, `runs`, `pattern`, `wikidata` (×1 and ×4), and thread counts (including 4 and 6 cores and low-thread paths), verifying RSS, exact output, and malformed-input error parity before switching the production default parallel in-memory and `decode_into` paths.

