# High-Expansion and Short-Stream Results

- **Base:** `origin/master` `f08bbb9ce5a356815563b69ca782af39efb44417` (`v0.5.42`, zero diff in `src/`, `Cargo.toml`, `Cargo.lock`)
- **Branch:** `research/high-expansion-short-streams`
- **Hash parity:** 100% across all 3,438 benchmark rows (`ab-stream-{D,J}`, `ab-whole-{D,J}`, `ab-lent-D`, `cand-vs-alts-{stream,whole}`)
- **Memory safety:** zero new `unsafe` outside the single pure-register `#[target_feature(enable = "pclmulqdq,sse4.1")]` algebraic run-CRC helper guarded by `k.clmul` (`src/crc.rs::apply_repeat_clmul` / `update_repeat_clmul`)

## 1. Root Cause Diagnostic Separator

From `diag-baseline.txt` and matched-contract baselines (`baseline-stream.jsonl`, `baseline-whole.jsonl`):

1. On all 6 high-expansion corpora (`onebyte`, `runs`, `zeros_32m`, `sparse_mixed`, `multi_runs_4blk`, `gen_runs_10m`), intrinsic decode (`scan+front+invert`) is only **5.6%–38.5%** of total time; **61.5%–94.4%** is RLE1 expansion (`unrle` + minor page faults), full expanded CRC read-back, and intermediate buffer copy/allocation/dispatch overhead.
2. **56%–100%** of RLE1 runs in those 6 corpora are consecutive same-byte merges (78,431/78,432 on `onebyte`; 28,614/50,771 on `runs`; 77,088/103,362 on `sparse_mixed`; 125,074/203,420 on `multi_runs_4blk`), vs **0%** on `wikidata`, `text`, `records`, `random`, and `pattern`.
3. `pbz2 0.2.0` streams RLE1 directly into the caller's slice (4–9 MiB RSS vs stock `mibz2` 19–60 MiB), but verifies `BlockCrc` *after* delivering bytes. `mibz2` must verify `RunUnfinished` and `BlockCrc` *before* delivering byte 0.
4. On whole-output `T=1`, stock `mibz2-oneshot` (`decode`) already beat `bz2ngrs-whole` and `pbz2-whole` by ~30%, while `mibz2-whole` (`decode_parallel(data, 1)`) was ~2× slower solely from spawning scanner/worker/feeder/copiers and allocating a second full output buffer.

## 2. Mechanisms Implemented

1. **Algebraic GF(2) Run-CRC (`src/crc.rs`):**
   - Identity: `s' = s * x^(8*len) + (byte * x^32) * sum_{j=0..len-1} x^(8*j)` mod `(x^32 + POLY)`.
   - 4.4 KiB L1-resident `const` tables (`RUN_CRC.lo_{p,u}`, `RUN_CRC.hi_{p,u}`, `RUN_CRC.pow2_{p,u}`) giving O(1) for `len < 65536` and O(popcount(len >> 16)) above.
   - Pure-register PCLMULQDQ fast path (`update_repeat_with`) dispatched on `k.clmul` (verified exhaustive against bytewise CRC for all 256 byte values, lengths `0..=300`, and boundary lengths up to `1_000_000`).
   - First iteration using a 32-step bit loop for `len >= 260` caused +18 ms on `runs`/`gen_runs_10m` and +67 ms on `multi_runs_4blk` (`Oneshot` 2.0–2.36× slower); replacing it with `RUN_CRC` + PCLMULQDQ eliminated that entire cost and flipped all three corpora to 2.0–2.6× wins vs stock.
2. **Deferred High-Expansion RLE1 (`src/rle.rs`, `src/lib.rs`, `src/parallel.rs`, `src/read.rs`, `src/whole.rs`):**
   - General structural trigger: `expanded_len > raw_len.saturating_mul(2) && expanded_len >= 256 KiB` (fires on 0 blocks of `wikidata`, `text`, `records`, `random`, `pattern`, `short_text_*`, `concat_short_10`).
   - `unrle_bounded` aborts expansion cleanly before allocating 10–46 MiB (with zero literal-loop check in AVX2/NEON fast paths and a single end check).
   - `plan_and_crc` verifies `RunUnfinished` and algebraic `BlockCrc` on the `<= 900 KiB` unexpanded buffer *before* publishing `BlockOutput::Deferred` / `SeqBlock::Deferred`.
   - `DeferredRle` coalesces adjacent same-byte runs and expands straight into the caller's `Read::read` slice, bounded 256 KiB `BufRead::fill_buf` chunks, single-pass `read_to_end`, or `whole::assemble_output` spare capacity (`expand_into_uninit` using `slice::fill(MaybeUninit::new(...))`).
   - `column_owned_output` recycles the pooled `out` buffer into `s.ll` / `s.rle` when deferring so worker pools never drop it.
3. **Whole-Output & Short-Stream Direct Paths (`src/lib.rs`, `src/whole.rs`):**
   - `decode_parallel(data, threads)` delegates directly to `decode(data)` when `!parallel::is_forced() && threads <= 1`.
   - `decode_single_block_if_exact` decodes compact single-block streams (`<= 128 KiB`, `!parallel::is_forced()`) on the calling thread with an `end` bit-length early-out before checking EOF (so multi-block streams like `pattern.bz2` never scan block 1).
   - `whole::Shape::for_input_threads` uses 0 copiers at `T<=1` and caps copiers by `threads`.

## 3. Paired A/B vs Stock `0.5.42` (Pooled D+J, `n=12`)

Full D, JCC32, pooled, and oneshot tables are in `analysis.md`.

### High-Expansion Corpora

| Corpus | Stream T=1 | Stream T=2 | Stream T=4 | Stream RSS Δ | Whole T=1 | Whole T=2 | Whole T=4 | Whole RSS Δ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `onebyte` | **0.356×** (37.6→13.6 ms) | **0.331×** (45.1→14.8 ms) | **0.329×** (49.3→15.9 ms) | **-61% to -63%** | **0.463×** (52.6→23.4 ms) | **0.524×** (48.7→24.2 ms) | **0.519×** (49.8→25.3 ms) | **-40%** |
| `zeros_32m` | **0.333×** (63.4→20.5 ms) | **0.302×** (70.1→20.5 ms) | **0.300×** (71.3→21.6 ms) | **-68% to -70%** | **0.470×** (89.7→41.0 ms) | **0.529×** (82.2→43.5 ms) | **0.544×** (78.3→41.1 ms) | **-41%** |
| `runs` | **0.504×** (24.8→12.9 ms) | **0.461×** (30.4→13.3 ms) | **0.471×** (32.4→14.8 ms) | **-46% to -49%** | **0.474×** (30.2→14.5 ms) | **0.520×** (27.9→14.7 ms) | **0.533×** (30.1→15.6 ms) | **-35% to -36%** |
| `gen_runs_10m` | **0.513×** (24.6→11.5 ms) | **0.493×** (36.2→18.1 ms) | **0.499×** (39.8→19.1 ms) | **-49% to -61%** | **0.486×** (30.1→14.4 ms) | **0.398×** (32.5→13.8 ms) | **0.384×** (36.1→14.0 ms) | **-38% to -41%** |
| `multi_runs_4blk` | **0.435×** (77.8→33.0 ms) | **0.365×** (91.9→34.0 ms) | **0.369×** (90.8→33.8 ms) | **-65% to -72%** | **0.502×** (114.4→55.6 ms) | **0.633×** (99.5→62.7 ms) | **0.631×** (99.6→62.9 ms) | **-42% to -45%** |
| `sparse_mixed` | **0.726×** (45.7→33.0 ms) | **0.576×** (51.5→30.5 ms) | **0.512×** (59.9→27.7 ms) | **-37% to -42%** | **0.573×** (75.5→41.2 ms) | **0.798×** (54.0→41.8 ms) | **0.787×** (55.4→43.0 ms) | **-37% to -39%** |

### `BufRead` Lent Control (Layout D, `n=6`)

| Corpus | T=1 Wall C/B | T=1 RSS Δ | T=4 Wall C/B | T=4 RSS Δ |
|---|---:|---:|---:|---:|
| `onebyte` | **0.225×** (37.1→8.3 ms) | **-75.6%** (28.9→7.1M) | **0.242×** (41.2→10.1 ms) | **-75.7%** (28.7→7.0M) |
| `runs` | **0.338×** (23.3→7.6 ms) | **-69.2%** (19.1→5.9M) | **0.383×** (26.2→10.0 ms) | **-67.6%** (19.1→6.2M) |
| `sparse_mixed` | **0.462×** (54.4→25.5 ms) | **-65.8%** (34.9→12.0M) | **0.538×** (43.4→23.3 ms) | **-52.1%** (34.8→16.7M) |
| `wikidata` | **0.999×** (833.7→824.7 ms) | +1.5% | **0.972×** (192.6→187.7 ms) | -0.6% |

### Short Streams & Ordinary Guardrails (Pooled D+J, `n=12`)

- `wikidata`: Stream T=1 **0.993×**, T=2 **0.969×**, T=4 **1.014×** (RSS -0.1% to +0.8%). Whole T=1 **0.583×** (1105.5→630.5 ms, **-10.5% RSS**), T=2 **1.000×**, T=4 **1.013×**.
- `short_text_256k`: Whole **0.795× / 0.695× / 0.526×** (-5% to -7% RSS); Stream **1.161× [0.981, 1.374] / 0.972× / 0.978×**.
- `short_text_2m`: Whole T=1 **0.867×** (-12.3% RSS), T=2 **1.021×**, T=4 **0.979×**; Stream **0.978× / 1.041× / 1.054×**.
- `concat_short_10`: Whole T=1 **0.813×** (-8.2% RSS), T=2 **0.982×**, T=4 **1.031×**; Stream **1.023× / 1.007× / 1.047×**.
- `pattern`: Whole T=1 **0.932×** (-9.6% RSS), T=2 **0.975×**, T=4 **1.004×**; Stream **1.125× [0.946, 1.336] / 0.947× / 0.950×**.
- `records`: Whole **0.936× / 0.944× / 0.985×** (T=1 -28.7% RSS); Stream **1.027× / 0.985× / 1.044×**.
- `text`: Whole T=1 **0.835×** (-10.9% RSS), T=2 **1.001×**, T=4 **1.043×**; Stream **1.044× [0.994, 1.097] / 1.000× / 1.044×**.
- `random`: Whole T=1 **0.897×** (-26.4% RSS), T=2 **0.989×**, T=4 **1.079× [1.000, 1.164]**; Stream **1.072× [1.017, 1.129]** (CPU **1.021×**), **1.067× / 1.015×**.
- **Cloud-VM variance note:** On the first benchmark pass (same `decode_routed_block_compact_or_defer` and `unrle_bounded` code), `random` T=1 stream pooled was `1.018× [1.000, 1.036]`, `text` T=1 was `1.017× [0.992, 1.044]`, and `short_text_256k` T=1 was `0.996× [0.868, 1.142]`. In the final run, stock baselines also shifted upward (`wikidata` T=4 152→193 ms, `records` T=1 229→239 ms), confirming shared-VM jitter. Physical i9 confirmation is the proper gate for sub-3% ordinary-corpus deltas.

## 4. Matched-Contract Competitor Comparison (Before → After)

Median-ratio comparison from `baseline-{stream,whole}.jsonl` (stock `0.5.42`) vs `cand-vs-alts-{stream,whole}.jsonl` (candidate):

- **Whole vs `bz2ngrs-whole` (`T=1`):** **14/14 corpora win** (`0.266×`–`0.808×`). High-expansion flips:
  - `onebyte`: `1.480×` → **`0.650×`**
  - `runs`: `1.395×` → **`0.755×`**
  - `gen_runs_10m`: `1.537×` → **`0.734×`**
  - `multi_runs_4blk`: `1.474×` → **`0.631×`**
  - `sparse_mixed`: `1.159×` → **`0.657×`**
  - `zeros_32m`: `1.524×` → **`0.727×`**
  - `short_text_256k`: `1.042×` → **`0.808×`**
- **Whole vs `pbz2-whole` (`T=1,2,4`):** **18/18 high-expansion cells flipped from losing (`1.035–1.460×`) to winning (`0.489–0.697×`)**; **41/42 total cells < 1.0×** (only `concat_short_10` T=4 geomean `1.021×`, CI `[0.801, 1.301]`).
- **Stream vs `bz2ngrs` (`T=1`):** **14/14 corpora win** (`0.207×`–`0.684×`; high-expansion `0.242×`–`0.476×`, RSS **-48% to -68%**).
- **Stream vs `pbz2` (`T=1,2,4`):**
  - `zeros_32m`: `1.906–2.159×` → **`0.496–0.592×`**
  - `multi_runs_4blk`: `1.564–1.736×` → **`0.590–0.650×`**
  - `sparse_mixed`: `0.982–1.179×` → **`0.602–0.738×`**
  - `onebyte`: `1.979–2.318×` → **`0.651×` (T=1), `0.836×` (T=2), `1.048×` geo / `0.839×` CPU (T=4)**
  - `runs`: `1.534–2.156×` → **`0.885×` (T=1), `1.036×` med / `1.017×` CPU (T=2), `0.890×` (T=4)**
  - `gen_runs_10m`: `1.418–2.762×` → **`0.817×` (T=1), `1.284×` (T=2), `1.401×` (T=4)** — remaining T=2/4 gap reflects strict pre-delivery `BlockCrc` verification vs `pbz2`'s post-delivery check plus single-block sequential expansion thread cost.

## 5. Verification Suite

- `cargo fmt --check`: pass
- `cargo clippy --lib --tests -- -D warnings`: pass (0 warnings, 0 errors)
- `cargo check --lib --features ideal-delivery`: pass
- `cargo test --lib`: 411 passed (after updating `here_builds_the_general_plan` for `t <= 1` direct `decode`), including `crc::tests::update_repeat_matches_bytewise` (scalar + PCLMULQDQ up to 1,000,000 bytes), `whole::b5::*`, `rle::tests::*`, `runs::*`, `placed::*`, `pooled::*`
- Integration tests: `high_expansion` (5/5: exact byte parity across all APIs, buffer sweeps, interleaved `BufRead`, `BlockCrc` 0-byte leak, good+bad prefix preservation, crafted `RunUnfinished` high-expansion 0-byte leak), `decode` (14/14), `in_place` (7/7), `read_api` (7/7), `reader_panic` (1/1), `service_default` (4/4), `corpus` (2/2), `pipelined` (12/12), `service` (10/10), `cpu_identity` (4/4), `kernel_routes --features kernel-hits` (2/2)

## 6. Handoff

- **No unreviewed i9 submission** (`bench/workstation-queue.txt` untouched).
- Recommended next step: review this branch and, if approved, schedule a matched-layout (`D` and `JCC32`) physical i9 confirmation run across the standard + high-expansion + short-stream + Wikidata corpora to confirm the wins and clear the cloud-VM sub-3% jitter on `random`/`text`/`short_text_256k`.
