# Frozen registration: `bench-direct-prefault-128k-i9`

Three-arm matched i9 follow-up comparing stock demand-zero faulting, `#3871`'s block-sized
`MADV_POPULATE_WRITE`, and `K1_chunked_mpw_128k` (128 KiB chunked `MADV_POPULATE_WRITE`) on the
exact `v0.5.35` release source (`de62367f42d7912b58bc93cbffe32e556aa2a11a`, whose `src/` and
`rust-toolchain.toml` are identical to candidate `f90814c81981a79478f63ddde203ea283016a7bf`).

**Mechanism evidence only; decides nothing in production.** Production promotion requires (1) i9
confirmation with guardrails intact, (2) independent B5 review of the `unsafe` code, and (3) a
separate production PR.

## Coordination with `#3871` and `release-0-5-35`

- Does **not** modify `#3871`'s frozen recipe `bench-direct-prefault-r2-i9`, its files under
  `research/whole-output-provisioning/r2/`, or `.just/stage-counters-i9.just`.
- Does **not** duplicate `#3871`'s queued work. This recipe is a follow-up that directly compares
  stock, block-sized, and 128 KiB chunked provisioning in one binary per build, with an unmultiplexed
  Comet Lake RFO/L2 hardware counter pass.
- **Queue ordering:** Wait for `release-0-5-35` work and `#3871`'s readback before setting any
  `ready/bench-direct-prefault-128k-i9` tag or adding a pinned master queue row.
- The unpinned row in this branch's `bench/workstation-queue.txt` exists solely so CI's
  `ab-recipe-validation` executes `validate-bench-direct-prefault-128k-i9` at this branch head.

## Exact Design

| item | value |
|---|---|
| source pin | `v0.5.35` = `de62367f42d7912b58bc93cbffe32e556aa2a11a` (identical `src/` to `f90814c8`) |
| arms (one binary per build) | `direct-plain` (`0`), `direct-mpw-block` (`1`), `direct-mpw-128k` (`2`) |
| capacity gate | `>= 16 MiB` (`MIN_CAP`); below 16 MiB all arms use stock first-touch faulting |
| reusable-buffer guard | `Decode::provision_mode` defaults to `0` and is only set inside `attempt_budget` (fresh `try_zeroed` output). `try_decode_into` always runs with `provision_mode == 0` |
| builds | `default` and `jcc32` (`RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`) |
| threads | `10` unrestricted (`--unpinned --settle 2 --prespin-ms 100 --sysfs-state`) |
| corpora | `wikidata-x4` (838.8 MB), `wikidata-distinct-1200` (853.2 MB), `text-x8` (63.5 MB), `text` (7.9 MB), `random` (2.0 MB) |
| timing rounds | `12` rounds (`2 × 3!`) × `3` arms × `5` corpora in **both** `default` and `jcc32` |
| hardware counters | separate post-timing `perf stat` pass (`counters_rfo.py`), `4` rotated reps × `3` arms × `2` Wikidata corpora × `3` unmultiplexed groups per build |
| estimate | `expect=30m` |

## What Is Timed

- **`api_s`**: the public `decode_parallel(data, threads)` call alone (bracketed by two
  `getrusage(RUSAGE_SELF)` reads for `call_user_s`, `call_sys_s`, `call_minflt`, `call_majflt`).
- **`wall`**: inside-process span covering reading the compressed input, calling `decode_parallel`,
  hashing the output, reading `AnonHugePages` from `/proc/self/smaps_rollup` (`huge_now()`), and
  dropping the output buffer. Excludes process spawn and exit. Both arms share the same extras,
  so `wall` dilutes pure `api_s` differences slightly toward `1.0`.

## Route Proof & Voiding Criteria (`score.py`)

Every row in both builds must satisfy:
- `err` empty and `termination == "success"`;
- exact output byte count and `ab` 64-bit output hash matching libbzip2 (`inputs.sha256`);
- `used_direct == true` and `forced_workers == null` (VM smoke uses `4` and is never i9 evidence);
- `arm_mode` matches arm (`0`, `1`, `2`), `provision_failed == 0`;
- on switched arms (`direct-mpw-block`, `direct-mpw-128k`) and `>= 16 MiB` corpora:
  `provision_bytes / out > 0.98` and `provision_calls > 0`;
- on `direct-plain` or `< 16 MiB` guards (`text`, `random`): `provision_calls == 0` and
  `provision_bytes == 0`;
- on `wikidata-x4` and `wikidata-distinct-1200`: median `provision_calls(direct-mpw-128k) > 3 ×`
  median `provision_calls(direct-mpw-block)` (proving chunking actually executed);
- single uniform THP policy across every row of both builds;
- positive finite `api_s`, `wall`, `cpu`, and `rss_kb`.

Any failure exits `2` (`VOID`) with the bundle preserved.

## Decision Rules (Frozen Before i9 Data)

All ratios are candidate over reference, paired by round, geometric mean with 95% t-interval
(`release_preflight.paired_ratio_ci`).

### Per-arm verdict vs `direct-plain` (`VERDICT_128K`, `VERDICT_BLOCK`, deciding on `default`)
1. **`SLOWER`**: either Wikidata corpus's `api_s` 95% CI lies wholly above `1.0`.
2. **`NOT ESTABLISHED`**: otherwise, `wikidata-x4` `api_s` 95% CI reaches `1.0`.
3. **`GAIN`**: `wikidata-x4` `api_s`, `wikidata-distinct-1200` `api_s`, and `wikidata-x4` `wall`
   95% CIs are wholly below `1.0`; no Wikidata or text loss escalated by `primary_tradeoff.assess`;
   `random` not > 5% slower beyond noise; peak RSS ratio `<= 1.01` on all 5 corpora (a drop does
   not guard).
4. **`GAIN WITH GUARDS`**: `wikidata-x4` `api_s` gains beyond noise, but at least one check in (3)
   triggers; all triggering reasons are listed.

### Head-to-head (`HEAD_TO_HEAD`: `direct-mpw-128k / direct-mpw-block` on `default` `api_s`)
- **`128K-BEATS-BLOCK`**: both `wikidata-x4` and `wikidata-distinct-1200` 95% CIs wholly below `1.0`.
- **`BLOCK-BEATS-128K`**: both wholly above `1.0`.
- **`128K-BEATS-BLOCK-X4-ONLY`** / **`BLOCK-BEATS-128K-X4-ONLY`**: `x4` alone establishes direction.
- **`TIED`**: otherwise.

`jcc32` results (all 5 corpora), `others_busy`, and the unmultiplexed RFO/L2 counter pass are
reported in full and never hidden; any `jcc32` loss beyond noise is explicitly flagged.

## Why Separate From `#3871`

`#3871` tests block-sized (~880 KiB) `MADV_POPULATE_WRITE`. On the VM (2 MiB L2), 128 KiB and
880 KiB both beat first-touch, with 128 KiB faster (`mem_model.c`: `119.4 ms` vs `131.6 ms`). On
the i9-10900K (256 KiB private L2), an ~880 KiB block exceeds L2 by ~3.5×, risking L2 eviction of
freshly zeroed lines before `Program::emit` touches byte 0. This follow-up tests that hypothesis
directly with matched timing and L2/RFO counters.

See `PREDICTIONS.md` for pre-registered timing and counter expectations, and `B5_AUDIT.md` for the
safety scope and pre-promotion checks.
