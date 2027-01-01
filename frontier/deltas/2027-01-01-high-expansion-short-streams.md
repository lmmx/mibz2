# Delta: High-Expansion Deferred RLE1, Algebraic Run-CRC, and Short-Stream Direct Paths

- **Date:** 2027-01-01
- **Branch:** `research/high-expansion-short-streams`
- **Base:** `f08bbb9ce5a356815563b69ca782af39efb44417` (`v0.5.42`, 0 diff in `src/`, `Cargo.toml`, `Cargo.lock`)
- **Evidence:** `research/composition-probes/high-expansion-short-streams/` (`README.md`, `RESULTS.md`, `PRICING.md`, `analysis.md`, `analyze.py`, `diag/`, raw JSONLs)
- **Status:** Verified locally, pushed for review. **NO unreviewed i9 submission** (`bench/workstation-queue.txt` untouched).

## Diagnostic Finding

On all 6 high-expansion corpora (`onebyte`, `runs`, `zeros_32m`, `sparse_mixed`, `multi_runs_4blk`, `gen_runs_10m`), intrinsic decode (`scan+front+invert`) is only **5.6%–38.5%** of time; **61.5%–94.4%** is RLE1 expansion, full expanded CRC read-back, and intermediate copy/allocation/dispatch overhead. On whole-output `T=1`, `mibz2-oneshot` already beat `bz2ngrs-whole` and `pbz2-whole` by ~30%, while `mibz2-whole` (`decode_parallel(data, 1)`) paid ~2× purely for thread spawning and a second output buffer.

## Changes (Zero Overlap with `#4233`, C4, or StreamPool)

- `src/crc.rs`: L1-resident 4.4 KiB `RUN_CRC` tables (`lo`, `hi`, `pow2`) + pure-register PCLMULQDQ `update_repeat_with` (O(1) for `len < 65536`), verified exhaustively against bytewise CRC up to 1,000,000 bytes.
- `src/rle.rs`: general structural trigger `expanded_len > raw_len.saturating_mul(2) && expanded_len >= 256 KiB` (0 hits on `wikidata`, `text`, `records`, `random`, `pattern`, `short_text_*`, `concat_short_10`); `unrle_bounded`, `unrle_in_place_or_defer`, `plan_and_crc`, coalesced `expand_all_into`, and `DeferredRle` (`expand_into_slice`, `expand_into_uninit` via `slice::fill(MaybeUninit::new(...))`).
- `src/lib.rs`, `src/parallel.rs`, `src/read.rs`, `src/whole.rs`: `BlockOutput::{Expanded, Deferred}` verifying `RunUnfinished` and algebraic `BlockCrc` *before* delivering byte 0; direct streaming expansion into caller buffers (`Read::read`, bounded 256 KiB `BufRead::fill_buf`, single-pass `read_to_end`, `whole::assemble_output`); pooled buffer recycling when deferring; `decode_parallel(data, 1)` -> `decode(data)` and `decode_single_block_if_exact` (<= 128 KiB, `!parallel::is_forced()`, bit-length early-out); `whole::Shape::for_input_threads`.
- `tests/high_expansion.rs`: exact-byte parity across all APIs, buffer sweeps, interleaved `BufRead`, and 0-byte-leak `BlockCrc` / `RunUnfinished` parity.

## Key Results (4-vCPU Xeon, `AB_SAMPLE_MS=0`, 100% Hash Parity Across 3,438 Rows)

- **Paired A/B vs stock `0.5.42` (pooled D+J, `n=12`):**
  - High-expansion **Stream**: `onebyte` **0.329–0.356×** (-61–63% RSS), `zeros_32m` **0.300–0.333×** (-68–70% RSS), `runs` **0.461–0.504×** (-46–49% RSS), `gen_runs_10m` **0.493–0.513×** (-49–61% RSS), `multi_runs_4blk` **0.365–0.435×** (-65–72% RSS), `sparse_mixed` **0.512–0.726×** (-37–42% RSS).
  - High-expansion **Whole**: `onebyte` **0.463–0.524×** (-40% RSS), `zeros_32m` **0.470–0.544×** (-41% RSS), `runs` **0.474–0.533×** (-35–36% RSS), `gen_runs_10m` **0.384–0.486×** (-38–41% RSS), `multi_runs_4blk` **0.502–0.633×** (-42–45% RSS), `sparse_mixed` **0.573–0.798×** (-37–39% RSS).
  - **`BufRead` lent control (D):** `onebyte` **0.225–0.242×** (-75.6% RSS), `runs` **0.338–0.383×** (-68–69% RSS), `sparse_mixed` **0.462–0.538×** (-52–66% RSS), `wikidata` **0.972–0.999×**.
  - **Ordinary & short:** `wikidata` stream **0.969–1.014×**, whole T=1 **0.583×** (1106→631 ms, -10.5% RSS), T=2/4 **1.000×/1.013×**; `short_text_256k` whole **0.526–0.795×**; `concat_short_10` whole T=1 **0.813×**. Cloud-VM jitter noted on `random` T=1 stream (final `1.072×`, CPU `1.021×`; prior run `1.018×`).
- **Matched-contract competitors (before → after):**
  - **Whole vs `bz2ngrs-whole` (T=1):** **14/14 win** (`0.266–0.808×`; all 6 high-exp flipped from `1.159–1.537×` to `0.631–0.755×`).
  - **Whole vs `pbz2-whole` (T=1,2,4):** **18/18 high-exp flipped** (`1.035–1.460×` → `0.489–0.697×`); 41/42 total cells < 1.0×.
  - **Stream vs `bz2ngrs` (T=1):** **14/14 win** (`0.207–0.684×`, high-exp RSS -48–68%).
  - **Stream vs `pbz2` (T=1,2,4):** `zeros_32m` **0.496–0.592×**, `multi_runs_4blk` **0.590–0.650×**, `sparse_mixed` **0.602–0.738×**, `onebyte` **0.651×/0.836×/1.048× geo (0.839× CPU)**, `runs` **0.885×/1.036× med/0.890×**, `gen_runs_10m` **0.817×/1.284×/1.401×**.

## Verification

- `cargo fmt --check`, `cargo clippy --lib --tests -- -D warnings`, `cargo check --lib --features ideal-delivery`: pass.
- `cargo test --lib`: 411 passed (incl. updated `here_builds_the_general_plan` for `t <= 1`).
- Integration tests: `high_expansion` (5/5), `decode` (14/14), `in_place` (7/7), `read_api` (7/7), `reader_panic` (1/1), `service_default` (4/4), `corpus` (2/2), `pipelined` (12/12), `service` (10/10), `cpu_identity` (4/4), `kernel_routes --features kernel-hits` (2/2).

## Next Action

Review `research/high-expansion-short-streams`; if approved, queue a matched-layout (`D` and `JCC32`) physical i9 confirmation run (including `wikidata`, `random`, `text`, `pattern`, `onebyte`, `runs`, and varied high-expansion/short inputs) before merging.
