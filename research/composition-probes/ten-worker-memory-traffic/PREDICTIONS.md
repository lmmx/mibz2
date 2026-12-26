# Predictions and frozen decision rule: `ten-worker-memory-traffic` (i9 comparison)

Frozen before any i9 measurement of `0.5.38` (`a60552acc7deef25c68515f50932acc87cb3634f`) or `a2.patch`.
Research only: no `src/` change, no release decision, no queue row appended here.

## 1. Question

On the physical i9-10900K (Comet Lake-S, 10C/20T, 32 KiB L1d / 256 KiB L2 per core, 20 MiB shared L3),
running fresh-output `mibz2::decode_parallel` on `wikidata-x4.bz2` (838,800,784 decoded bytes):

1. **Current traffic baseline:** What are `0.5.38`'s actual wall time (`call_ms`), `getrusage` (`user_us`,
   `sys_us`, `minflt`, `maxrss_kb`), core PMU (`llc_miss`, `offcore_rfo`, `l2rq_rfo_miss`, `stall_mem`),
   and machine-wide memory-controller bytes (`uncore_imc/data_reads/` + `uncore_imc/data_writes/`) at
   10 unpinned threads (and, diagnostically, at 8 threads on 8 physical cores)?
2. **Intervention (`A2` = `a2.patch`):** Separating `Program::tape` from `Buffer::pre` (monotonic
   `reserve_exact`, never swapped with `s.ll`) and copying small `mtf_compact` outputs (`n <= 64 KiB`)
   into `buf.pre` removes **133.65 MB** of repeated `memset` zero-fill at 10 workers (and **202.9 MB**
   at 1 worker), **-50.22M `Ir` (-2.15%)**, **-50.33M `Dw` (-17.6%)**, **-190.1 MB/x4** of `256 KiB` L2
   write misses, and **-68.6 MB/x4** of `2 MiB` L3-share write misses in deterministic simulation, while
   lowering `peak_pending_cap_bytes` from **41.06 MB** to **24.77 MB**. Does it cut **both** wall time
   **and** measured DRAM traffic on the i9-10900K without regressing guards or peak RSS?

## 2. Exact contract

- **Baseline (`base`):** unmodified `git archive a60552acc7deef25c68515f50932acc87cb3634f` (v0.5.38).
- **Candidate (`A2`):** same pin + `a2.patch` (SHA-256 `eddcc0c659273a05fa8bf698bc0cbc49e7b45604f8738ab1b9f225d6dd31a69f`),
  14 lines of safe Rust (`src/open/out_tail_tour/program.rs` + `src/placed/contiguous.rs`).
- **Build:** `rustc 1.99.1`, `cargo build --locked --release`, default features.
- **Primary input:** `wikidata-x4.bz2` (4x `corpora/wikidata.bz2`, SHA-256
  `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, 838,800,784 decoded bytes,
  FNV-1a-64 `d5cc8377f4962d85`).
- **Process boundary:** one fresh subprocess per call; output kept live (`--keep`) until after wall,
  `getrusage`, and `perf stat` brackets close. Output digest verified outside the timing/counter phases
  (and on one verified check per arm).
- **Design (one attempt):**
  - `time` phase: 12 paired rotated rounds of `{base, A2}` at 10 threads unpinned on `wikidata-x4.bz2`,
    plus 6 paired rounds of `base` and `A2` on `wikidata.bz2` (x1, 10 threads) and `text.bz2` (guard,
    if present), and 6 rounds of `base` at 8 threads unpinned (diagnostic only, different route noted).
  - `imc` phase: 6 paired rotated rounds of `{base, A2}` at 10 threads unpinned on `wikidata-x4.bz2`
    under `perf stat -a --delay=-1 --control fifo` counting `uncore_imc/data_reads/` and
    `uncore_imc/data_writes/` **together with `call_ms` in the same bracket**, plus 3 diagnostic rounds
    of `base` at 8 threads.
  - `count` phase: 3 paired rotated rounds of `{base, A2}` at 10 threads unpinned on `wikidata-x4.bz2`
    per unmultiplexed group (`priv`, `rfo`, `llc`, `stall`, each <=3 programmable events).

## 3. Predictions (registered before any i9 data)

| Quantity | Prediction | Range |
|---|---|---|
| `base` `0.5.38` x4 10T `call_ms` median | 126 ms | 120 to 132 ms |
| `base` `0.5.38` x4 10T IMC total (`read + write`, decimal GB) | 3.15 GB | 2.70 to 3.60 GB |
| `A2 / base` x4 10T `call_ms` geometric mean paired ratio | 0.978 | 0.955 to 0.998 |
| `A2 - base` x4 10T IMC total (`read + write`, MB) | -110 MB | -260 to +10 MB |
| `A2 - base` x4 10T `user_us` (core-ms) | -25 ms | -50 to -5 ms |
| `A2 / base` x4 10T `maxrss_kb` ratio | <= 1.00 | 0.97 to 1.02 |
| `A2 / base` `text.bz2` 10T `call_ms` ratio | 1.000 | 0.985 to 1.015 |

## 4. Frozen decision rule

Applied mechanically by `score.py` to `counts.jsonl`:

1. **Validity gates** (all required; failure => `INVALID`):
   - Both arms decoded exact FNV-1a-64 (`d5cc8377f4962d85` on x4, `38e3c98a3b10adaa` on x1).
   - At least 10 of 12 paired `time` rounds and 5 of 6 paired `imc` rounds succeeded without failure.
   - All `imc` events show `enabled_pct >= 99.0`.
   - `AnonHugePages` == 0 reported in `machine.txt` / untouched THP.
2. **Primary verdicts** (paired log-ratio 95% t-interval for `A2 / base` on `time` `call_ms`, and paired
   mean difference 95% t-interval for `A2 - base` on `imc` total decimal MB):
   - **`ADOPT_CANDIDATE`:** `time` ratio 95% CI upper bound `< 0.990` (at least 1% wall gain resolved),
     `imc` total delta 95% CI upper bound `< -25.0 MB` (or `<= +25.0 MB` if `time` CI upper `< 0.975`),
     `maxrss_kb` median ratio `<= 1.020`, and (if run) `text.bz2` `call_ms` ratio 95% CI upper `<= 1.020`.
   - **`TRAFFIC_ONLY`:** `imc` total delta 95% CI upper bound `< -25.0 MB`, `time` ratio CI overlaps
     `[0.990, 1.010]` (traffic fell measurably without resolving >=1% wall gain).
   - **`TIME_ONLY`:** `time` ratio 95% CI upper bound `< 0.990`, `imc` delta CI overlaps `[-25, +25] MB`.
   - **`STOP`:** neither resolved benefit, or `time` ratio CI lower bound `> 1.005`, or `maxrss_kb` median
     ratio `> 1.020`, or `text.bz2` CI lower bound `> 1.020`.

No same-pin retry; a failed, noisy, or inconclusive run stands. `base`'s measured traffic and time are
recorded regardless of `A2`'s verdict to calibrate the `0.5.38` cost map.
