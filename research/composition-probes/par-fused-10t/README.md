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
