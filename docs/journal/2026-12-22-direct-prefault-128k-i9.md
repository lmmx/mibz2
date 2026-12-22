# Journal: Frozen Three-Arm i9 Follow-Up for `K1_chunked_mpw_128k` (`v0.5.35`)

Date: 2026-12-22
Claim: `decoder-composition--direct-prefault-128k-i9` (mechanism `chunked-mpw-128k-direct-i9`)
Research PR: `#3882` (merged at `79d45962b0d8e77739f75e0ea83cafea92ad0f3e`, exact head `613b38cc364734b20f2e33ad3e56a37c51e70483`)
Source pin: `v0.5.35` (`de62367f42d7912b58bc93cbffe32e556aa2a11a`, identical `src/` and
`rust-toolchain.toml` to release candidate `f90814c81981a79478f63ddde203ea283016a7bf`)

## Context

Following PR `#3882`'s merged VM investigation of `decode_parallel`'s first-call output-memory cost
(`K1_chunked_mpw_128k` KEEP: `0.9337 / 0.9479` on `wikidata-x4` and `0.9387 / 0.8931` on
`wikidata-distinct-1200`; `K2_tile_nt_stream` STOP), owner direction requested advancing
`K1_chunked_mpw_128k` toward production by preparing a frozen three-arm i9 follow-up against stock
and `#3871`'s block-sized provisioning, finishing above-16-MiB malformed-input and Miri checks,
completing hard physical-memory-limit checks, ensuring already-populated reusable buffers incur zero
provisioning calls, and obtaining independent exact-head `FIT TO QUEUE` and B5 reviews so `#3884`
can queue immediately after `#3871`'s readback and the `0.5.35` History runs (`#3883`).

## Coordination

- PR `#3882` squash-merged cleanly at exact head `613b38cc364734b20f2e33ad3e56a37c51e70483`
  -> `79d45962b0d8e77739f75e0ea83cafea92ad0f3e`.
- Merged `origin/master` (carrying `#3883`'s four `0.5.35` History queue rows and merged `#3882`)
  into `research/direct-prefault-128k-i9` without force-push.
- Moved recipe definitions into `.just/factorial-sstar-guardrail-followup-i9.just` (already
  imported, existing recipe retired) so `Justfile`, `#3871`'s `.just/stage-counters-i9.just`, and
  `research/whole-output-provisioning/` stay completely untouched.
- `#3871` (`bench-direct-prefault-r2-i9`) is NOT modified, duplicated, or altered. No returned
  `#3871` i9 evidence existed on `origin/evidence` at registration time.
- No `ready/` tag or pinned master queue row is set on this branch. Queueing waits behind
  `#3871`'s readback and `#3883`'s `0.5.35` History runs through ordinary queue/signal rules.

## What Was Built (`research/composition-probes/direct-prefault-128k-i9/`)

- **`prov128.rs`:** Single `unsafe { madvise(..., MADV_POPULATE_WRITE) }` boundary outside
  `#![forbid(unsafe_code)]` modules (`src/placed*` and `src/open*` remain safe). Pure-Rust
  overflow-safe range helpers (`aligned_block_range`, `next_chunk_range`), sticky `UNSUPPORTED`
  latch on `EINVAL`/`ENOSYS`, per-block fallback on `ENOMEM`/`EFAULT`, and `miri_*` tests for real
  slice provenance, monotonic chunk coverage, and scoped-thread atomics.
- **Structural reusable-buffer exclusion:** `Decode::provision_mode` defaults to `0` in
  `Decode::new` and is only set inside `attempt_budget` on fresh `demand_zero::try_zeroed`
  allocations with `capacity >= 16 MiB`. `try_decode_into` always runs with `provision_mode == 0`,
  never calling `madvise` even concurrently.
- **Frozen three-arm design (`README.md`, `PREDICTIONS.md`, `score.py`, `test_score.py`):**
  - Arms: `direct-plain` (`0`), `direct-mpw-block` (`1`), `direct-mpw-128k` (`2`) in one binary per
    build (`default` and `jcc32`, zero compiler warnings).
  - `12` balanced rounds (`2 × 3!`) × `5` corpora (`wikidata-x4`, `wikidata-distinct-1200`,
    `text-x8`, `text`, `random`) at `10` unrestricted threads in **both** builds.
  - Separate `api_s` and `wall` (explicitly noting `smaps_rollup` is outside `api_s`, inside `wall`).
  - Separate post-timing unmultiplexed Comet Lake `perf stat` pass (`counters_rfo.py`) measuring
    `l2_miss`, `l2_rfo_miss`, `l2_all_rfo`, `offcore_demand_rfo`, `llc_misses`, `cycles:u`,
    `cycles:k`, `instructions`, and `minor-faults` with graceful fallback when `perf` is unavailable.
  - Predictions frozen **before** i9 data: expected `128k / plain` `api_s` `0.94` (`0.90–0.98`),
    `block / plain` `0.97` (`0.94–1.00`), `128k / block` `0.97` (`0.93–1.00`); `l2_rfo_miss`
    `0.60–0.88×` and `offcore_demand_rfo` `0.65–0.92×` for `128k / block` on Comet Lake's 256 KiB L2.

## Pre-Promotion Verification (VM — Not i9 Timing Evidence, Staged Stamp `85273e12179a`)

- **Nightly Miri (`results/miri.txt`):** `6/6` `prov128::tests` PASS (`114.30s`, `rustc 1.103.0-nightly`, `miri 0.1.0`, zero UB).
- Unit & harness tests: `prov128::tests` `6/6`, `placed::contiguous::` `21/21`, `test_score.py` `10/10`, `bench/test_workstation_queue.py` `12/12`, zero-warning `default` (`2ae4cfb0…`) and `jcc32` (`94cdcc38…`) builds.
- `results/checks.txt`:
  - `exact`: `8/8` corpora exact (`runs`/`pattern` refuse direct with `calls=0`).
  - `reuse` (`try_decode_into`): `3` corpora × arms `1`/`2` × `3` passes — exact output, `calls=0`, `bytes=0`.
  - `LD_PRELOAD` `madvise` refusal: `EINVAL`/`ENOSYS` latch after 1 call; `ENOMEM`/`EFAULT` fail cleanly once per block; standalone `direct-mpw-128k` `REFUSE_AFTER=3` (`ENOMEM`) returned exact bytes (`calls=67, bytes=393216, failed=64`).
  - Exact error-string malformed parity: `1,200/1,200` on `text.bz2` (`ok=1, err=1199`); `16/16` targeted above-16-MiB on `text-x8.bz2` (`63.5 MB`, `ok=2, err=14`, `calls=[0, 913, 7383]`); `16/16` targeted above-16-MiB on `wikidata-x4.bz2` (`838.8 MB`, `ok=1, err=15`, `calls=[0, 13418, 93919]`).
  - `RLIMIT_AS`: `384 MiB` `text-x8` all 3 arms `rc=0` exact; `512 MiB` `wikidata-x4` all 3 arms `rc=134` abort parity (`189678928` B).
- **Hard physical-memory limits (`results/memlimit_checks.md`, Docker cgroup v2, zero swap, 28 cases):**
  - `text-x8` `256/128 MiB` OK exact (`110.3–113.7 MiB`), `96/48 MiB` OOM `137`, `128 MiB + ENOMEM` OK exact (`failed=64/64`).
  - `wikidata-x4` `1536/1100/1024 MiB` OK exact (`870.1–871.8 MiB`), `512 MiB` OOM `137`, `1100 MiB + ENOMEM` OK exact (`failed=932/932`).

## Next Gates

1. Independent exact-head `Verdict: FIT TO QUEUE` and `B5 Verdict: ACCEPT` review on `#3884`.
2. CI green (`ab-recipe-validation`, `no-ai-attribution`, `pre-commit`).
3. Wait for `#3871` readback and `#3883`'s four `0.5.35` History runs, record `#3871` beside `PREDICTIONS.md`, then queue via `queue_rows.py` / `run-signal.yml`.
4. Score the three-arm i9 bundle against `PREDICTIONS.md` and either prepare the production PR or record the measured reason for STOP.
