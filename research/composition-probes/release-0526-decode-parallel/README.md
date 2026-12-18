# 0.5.26: the combined `decode_parallel` screen (release preflight, `decode_parallel` part)

Claim `release-0-5-26`. Frozen before data on 14 December 2026; pin pending.

## Why this screen exists

The 0.5.26 candidates change two different production paths:

| candidate | changes | seen by `bench/release_preflight.py` (`mibz2` arm, `BzReader::parallel`) |
|---|---|---|
| #3312 pinned-4 lazy 3/12 | the stream plan at pinned 4 threads | yes |
| #3294 whole-output first-touch | `decode_parallel`'s output assembly | no |
| #3317 pool dispatch | `decode_parallel` runs the whole-block pool from 10 unpinned threads on the i9 | no |

RELEASING §3.5 covers dispatch and Python delivery, and the owner's direction of about 10:00Z
on 14 December (journal #3319) asks that the final preflight "covers the newly changed production
paths" and that recalibration be incremental: "retain established calibration evidence for
unaffected paths and measure the parameters and interactions genuinely affected". #3294 and
#3317 also compose: from 10 unpinned threads the pool replaces the stream path that first-touch
speeds up, and #3317's own screen compared the pool with a stream path that lacked first-touch.
Their individual gains are not assumed to compound.

The stream path's calibration carries over: #3312 is the 0.5.25 sweep's own ADOPT at `a69b94ad`,
and neither #3294 nor #3317 touches `BzReader::parallel_workers`. `bench-release-preflight`
against `py-0.5.25` remains its check, #3312's known risk cell (text 4T) included.

## Design

`bench/cooperative/bench-release-0526-decode-parallel-i9.json` (now `recipe.draft.json`; it
moves there with `roles.candidate` set to the final pin). One `ab` built at the pin, so every
arm shares the decoder:

- `mibz2-whole-append` (reference): 0.5.25's shipped `decode_parallel` body, verbatim, through
  the public API (#3294's reference arm).
- `mibz2-dp-pool-from-10` (candidate): the production `decode_parallel`, refusing any run whose
  dispatch is not the registered one (the stream path below 10 threads, the pool from 10) or
  where the pool fell back (#3317's self-checking arm).
- `mibz2-dp-stream`: the stream path with first-touch. Below 10 threads it is the candidate's
  own code (an A/A control); from 10 it is the dispatch line's alternative.

Files, hashes and settle are #3294's. Threads 2, 4, 8, 10, 12, 20. `--unpinned`: Python's
default regime and the only one where the pool dispatches. Two batches of 8 rounds; about 864
runs, about 36 minutes at r1's cost; `budget_seconds` 3000.

The signal is valid only at a pin where `roles.candidate` equals the pin and
`git diff --quiet <candidate> <pin> -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs`
holds, after both #3294 and #3317 have merged and their `ab` arms coexist (the two PRs conflict
in `src/lib.rs` and `examples/ab.rs`; the arms named here must all exist at the pin).

Before signalling, the release holder also checks at the pin, from the code, that
`decode_parallel_stream` (the `mibz2-dp-stream` arm) assembles through #3294's first-touch path
(`whole::assemble`), and that `decode_parallel` delegates to it below 10 threads. Otherwise
CONTROL is not A/A and DISPATCH is not against the stream path with first-touch, so the screen
is not signalled until the code is fixed (review 6328519146).

## Frozen rule (`score.py`)

Statistics are #3294's: per cell, the geometric mean of the paired wall ratios with its 95%
interval; CPU likewise; the median VmHWM ratio and its median difference in MiB.

1. **RELEASE**, candidate over reference, every cell. §3.5's rule for this path:
   - FAIL on any primary (Wikidata, text) cell slower beyond noise (interval wholly above 1).
     A gain is not required.
   - PERFORMANCE-POLICY §2 rule 3 on secondaries: above 10% FAIL (owner-reserved); 5–10% FAIL
     unless a primary cell at that thread count is faster beyond noise by at least twice the
     loss, or the `random` ≤6% exception applies; up to 5% listed.
   - Rule 4 as amended: growth above 10% is reported; accepted when some primary cell is at
     least 5% faster beyond noise and growth is at most 64 MiB; otherwise WEIGH: the release
     holder weighs it under rule 4 and records the reasoning before publication. WEIGH is not a
     FAIL and forces no revert (review 6328519146).
   - §2d CPU notes are reported and never veto.
2. **CONTROL**, candidate over `mibz2-dp-stream` below 10 threads: reported. A cell excluding
   parity is recorded as instrument evidence, not a verdict.
3. **DISPATCH**, candidate over `mibz2-dp-stream` from 10 threads: HOLDS unless a primary cell is
   slower beyond noise (the stream path with first-touch faster), then NARROW. NARROW goes to
   #3317's C6 route (narrow or drop the dispatch at those counts) before publication.

A FAIL blocks publication. The offending candidate is reverted or repaired and the resulting pin
measured; this run is never repeated to chase a pass.

## Not measured here

Repeated in-process calls and Python's `PyBytes` copy are outside this contract (as in #3294).
Pinned regimes stay with `bench-release-preflight`.

## Amendment, before data (14 December 2026, about 11:40Z)

#3317's own §2c screen read back BLOCK (text 10T 1.158 [1.138, 1.179], 20T 1.138 [1.115, 1.163];
readback #3330), so 0.5.26 ships without the pool dispatch. The final pin is master
`87364978e979f9cd0d0d3293f3d8747b65dab44e` (#3312 + #3294). At that pin `mibz2-dp-pool-from-10`
would refuse every run from 10 threads and `mibz2-dp-stream` does not exist, and without a
dispatch the CONTROL and DISPATCH readings have no question to answer. The recipe therefore
moves to `bench/cooperative/bench-release-0526-decode-parallel-i9.json` with:

- `roles.candidate` = `87364978`;
- arms `mibz2-whole-append` (reference, 0.5.25's shipped `decode_parallel` body, unchanged) and
  `mibz2-whole`, which calls the public `mibz2::decode_parallel` at the pin, the production path
  (first-touch);
- `batch_seconds` 1200, `budget_seconds` 2400 and the investigation budget 3000 (two arms, as
  #3294's screen; about 576 runs, about 25 minutes).

Files, hashes, threads, `--unpinned`, settle and regime are unchanged. `score.py` computes only
the RELEASE reading with `CAND = "mibz2-whole"`; its rule is unchanged.

Why run it rather than reuse #3294's screen: the owner's decision of 14 December
(decisions.md, "incremental, architecture-aware §5c recalibration") requires the final combined
§3.5 preflight to cover `decode_parallel`. #3294's screen ran at `d67a3c7b`, `--spread`, before
#3312 merged. This run is at the final pin, unpinned (Python's default), alongside
`bench-release-preflight`'s `mibz2` cells at the same pin against `py-0.5.25`. Together they
cover the stream decoder against the published release and the assembly against 0.5.25's.
