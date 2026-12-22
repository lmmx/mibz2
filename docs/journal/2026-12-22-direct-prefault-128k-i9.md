# Journal: Frozen Three-Arm i9 Follow-Up for `K1_chunked_mpw_128k` (`v0.5.35`)

Date: 2026-12-22
Claim: `decoder-composition--direct-prefault-128k-i9` (mechanism `chunked-mpw-128k-direct-i9`)
Research PR: `#3882` (`research/first-call-output-memory` at `613b38cc364734b20f2e33ad3e56a37c51e70483`)
Source pin: `v0.5.35` (`de62367f42d7912b58bc93cbffe32e556aa2a11a`, identical `src/` and
`rust-toolchain.toml` to release candidate `f90814c81981a79478f63ddde203ea283016a7bf`)

## Context

Following PR `#3882`'s VM investigation of `decode_parallel`'s first-call output-memory cost
(`K1_chunked_mpw_128k` KEEP: `0.9337 / 0.9479` on `wikidata-x4` and `0.9387 / 0.8931` on
`wikidata-distinct-1200`; `K2_tile_nt_stream` STOP), owner direction requested advancing
`K1_chunked_mpw_128k` toward production by preparing a frozen three-arm i9 follow-up against stock
and `#3871`'s block-sized provisioning, completing hard physical-memory-limit checks, ensuring
already-populated reusable buffers incur zero provisioning calls, and obtaining independent B5
review before any production PR.

## Coordination

- PR `#3882` was opened first for the preserved Phase 1/2 research branch (zero `src/` edits).
- `#3871` (`bench-direct-prefault-r2-i9` at `b34494a1`) was NOT modified, duplicated, or altered.
  No returned `#3871` i9 evidence existed on `origin/evidence` at registration time.
- `v0.5.35` was verified on `origin` at `de62367f42d7912b58bc93cbffe32e556aa2a11a` (`git diff
  f90814c8 v0.5.35 -- src/ Cargo.toml Cargo.lock rust-toolchain.toml` shows only the `0.5.34 ->
  0.5.35` version lines in `Cargo.toml` and `Cargo.lock`).
- No `ready/` tag or pinned master queue row was added. This branch's unpinned row in
  `bench/workstation-queue.txt` exists solely for CI `ab-recipe-validation`. Queueing waits behind
  `release-0-5-35` work, `#3871`'s readback, green CI, and independent exact-head review.

## What Was Built (`research/composition-probes/direct-prefault-128k-i9/`)

- **`prov128.rs`:** Single `unsafe { madvise(..., MADV_POPULATE_WRITE) }` boundary outside
  `#![forbid(unsafe_code)]` modules (`src/placed*` and `src/open*` remain safe). Pure-Rust
  overflow-safe range helpers (`aligned_block_range`, `next_chunk_range`), sticky `UNSUPPORTED`
  latch on `EINVAL`/`ENOSYS`, and per-block fallback on `ENOMEM`/`EFAULT`.
- **Structural reusable-buffer exclusion:** `Decode::provision_mode` defaults to `0` in
  `Decode::new` and is only set inside `attempt_budget` on fresh `demand_zero::try_zeroed`
  allocations with `capacity >= 16 MiB`. `try_decode_into` always runs with `provision_mode == 0`,
  never calling `madvise` even concurrently.
- **Frozen three-arm design (`README.md`, `PREDICTIONS.md`, `score.py`, `test_score.py`):**
  - Arms: `direct-plain` (`0`), `direct-mpw-block` (`1`), `direct-mpw-128k` (`2`) in one binary per
    build (`default` and `jcc32`).
  - `12` balanced rounds (`2 × 3!`) × `5` corpora (`wikidata-x4`, `wikidata-distinct-1200`,
    `text-x8`, `text`, `random`) at `10` unrestricted threads in **both** builds.
  - Separate `api_s` and `wall` (explicitly noting `smaps_rollup` is outside `api_s`, inside `wall`).
  - Separate post-timing unmultiplexed Comet Lake `perf stat` pass (`counters_rfo.py`) measuring
    `l2_miss`, `l2_rfo_miss`, `l2_all_rfo`, `offcore_demand_rfo`, `llc_misses`, `cycles:u`,
    `cycles:k`, `instructions`, and `minor-faults` with graceful fallback when `perf` is unavailable.
  - Scorer voids runs lacking `used_direct == true`, `forced_workers == null`, exact `ab` hashes,
    empty `err`, uniform THP policy, `> 98%` provisioned share on switched `>= 16 MiB` corpora,
    `0` calls on `direct-plain`/`< 16 MiB`, or `provision_calls(128k) > 3 × provision_calls(block)`.
  - Predictions frozen **before** i9 data: expected `128k / plain` `api_s` `0.94` (`0.90–0.98`),
    `block / plain` `0.97` (`0.94–1.00`), `128k / block` `0.97` (`0.93–1.00`); `l2_rfo_miss`
    `0.60–0.88×` and `offcore_demand_rfo` `0.65–0.92×` for `128k / block` on Comet Lake's 256 KiB L2.

## Pre-Promotion Verification (VM — Not i9 Timing Evidence)

- `test_score.py`: `10/10` PASS; `bench/test_workstation_queue.py`: `12/12` PASS.
- `cargo test --lib prov128::tests`: `3/3` PASS; `placed::contiguous::`: `21/21` PASS.
- `results/checks.txt`:
  - `exact`: `8/8` corpora exact across arms `0`/`1`/`2` (`runs`/`pattern` refuse direct and fall
    back with `calls=0`). `wikidata-x4`: `calls=[0, 932, 6524]` (`7.00×`), `99.54%` bytes;
    `distinct-1200`: `calls=[0, 948, 6627]` (`6.99×`), `99.54% / 99.31%` bytes; `text-x8`:
    `calls=[0, 64, 520]` (`8.13×`), `99.59%` bytes; `< 16 MiB`: `calls=[0, 0, 0]`.
  - `reuse` (`try_decode_into`): `3` corpora × arms `1`/`2` × `3` passes — exact output,
    `calls=0`, `bytes=0`.
  - `LD_PRELOAD` `madvise` refusal: `EINVAL` (`22`) and `ENOSYS` (`38`) latch `UNSUPPORTED` after
    `1` call and return exact bytes; `ENOMEM` (`12`) and `EFAULT` (`14`) fail cleanly once per
    block (`64/64`) and return exact bytes; standalone `direct-mpw-128k` `REFUSE_AFTER=3` (`ENOMEM`)
    succeeded for `3 × 128 KiB = 393,216 B`, stopped immediately on the 4th chunk, failed once on
    each of the remaining 63 blocks (`67` calls, `64` failed), and returned exact bytes.
  - Malformed mutants: `1,200/1,200` on `text.bz2` (`ok=1`, `err=1199`), exact status & ok-byte
    parity across arms `0`/`1`/`2`.
  - `RLIMIT_AS`: `384 MiB` `text-x8` all 3 arms `rc=0` exact (`113.2–114.4 MiB`); `512 MiB`
    `wikidata-x4` all 3 arms `rc=134` abort parity.
- **Hard physical-memory limits (`results/memlimit_checks.md`, Docker cgroup v2, zero swap, 28 cases):**
  - `text-x8` `256 MiB` & `128 MiB`: all 3 arms `rc=0` exact (`111.6–116.9 MiB`).
  - `text-x8` `96 MiB` & `48 MiB`: all 3 arms cleanly cgroup OOM killed (`rc=137`).
  - `text-x8` `128 MiB + ENOMEM`: both switched arms `rc=0` exact (`failed=64/64`).
  - `wikidata-x4` `1536`, `1100`, `1024 MiB`: all 3 arms `rc=0` exact (`872.0–872.9 MiB`).
  - `wikidata-x4` `512 MiB`: all 3 arms cleanly cgroup OOM killed (`rc=137`).
  - `wikidata-x4` `1100 MiB + ENOMEM`: both switched arms `rc=0` exact (`failed=932/932`).
- Note: `miri` is not installed in this VM; recorded honestly in `B5_AUDIT.md`.

## Next Gates (Do Not Skip)

1. Independent exact-head `Verdict: FIT TO QUEUE` review and independent B5 review (`B5_AUDIT.md`).
2. Confirm CI green (`ab-recipe-validation`, `no-ai-attribution`, `pre-commit`).
3. Wait for `release-0-5-35` work and `#3871` (`bench-direct-prefault-r2-i9`) readback; record `#3871`
   findings beside `PREDICTIONS.md` before setting any `ready/` tag or pinned master queue row.
4. Only after the i9 run confirms a worthwhile first-call gain with guardrails intact (plus Miri on
   range helpers and independent B5 sign-off), open the production PR. Otherwise document why the VM
   gain failed to transfer.
