# Settle 0 against settle 2 on the i9: registration

Frozen before any data. Owner direction, 17 December 2026: remove the cause of slow releases,
the 2-second settle before every measurement.

## Why

`ab run --settle S` sampled the other processes' CPU use for S seconds, idle, before every
timed run, 2 s by default. That sample was about 57 of the 0.5.33 worker-count sweep's 63
minutes and 25 of its §3.5 preflight's 28. The i9 clock-modes verdict
(`docs/notebook/2026-11-28-i9-clock-modes-verdict.md`) found back-to-back runs (`--settle 0`)
as clean as a 2 s gap at 1 and 6 threads, pinned and unpinned (0 of 48 slow-clock runs at 6
threads either way), and only a 0.2 s gap harmful: it lands in the clock's ramp-down.

The settle did two jobs. Bench 3.10.0 separates them (`examples/ab.rs`): `--settle 0` now keeps
the check for other busy processes, reading them from the runs themselves (up to the latest
2 s of the invocation's runs since its last sample, each run's busy jiffies less the child's
and the held spinner's CPU, per-CPU shares where attributable, the remainder no CPU accounts
for counted as one CPU's, and the instantaneous runnable count). It
takes the ordinary 2 s sample only before an invocation's first run or when the others are
busy, and never leaves a shorter gap. `--settle-at T=S` pauses only at chosen thread counts.

**Pre-data amendment, 17 December 2026 (independent review of #3631, review 6398945049),
before any run:** (B1) as first written, a run with no attributable CPU (unpinned, or pinned
at full width) let a sustained one-core competitor through the window, which the 2 s sample
waits out; the window now counts the others no CPU accounts for as one CPU's, so it samples
there too, and the measured `ab` is the one the policy would adopt. (B2) the scorer also
reports, per cell and settle, the first run of each round against the second (the position
and carryover term; identical builds), reported and never judged. (B3) the window is up to
the latest 2 s, not at least 2 s. The decision rule below is unchanged.

## Question

On the cells the release recipes measure, does settle 0 measure as cleanly as settle 2: no
false differences, no more spread, the same clock, and no heat or power-limit drift from
running back to back?

## Design (`bench/settle_zero.py`, `just bench-settle-zero`)

- **Builds:** one `ab` at the queued pin and a byte-identical copy (`mibz2` against
  `mibz2@<copy>`). Any difference between them is false.
- **Corpora:** the Wikidata sample, one copy (`bench/wikidata.json`, as the preflight's
  primary), and the checked-in text corpus of the whole-output guards
  (`research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`). Short runs are where an
  idle gap or its absence shows most.
- **Threads:** 1, 4, 8, 10, 20.
- **Families:** pinned (`--spread`, the held spinner up to 10 threads: the preflight's and
  release scaling's placement) and unpinned (`--unpinned`: the sweep's unpinned family and the
  whole-output History and screen runs).
- **Blocks, per family:** settle 0, 2, 2, 0 (ABBA). 24 rounds in each settle-0 block, so it runs
  back to back about as long as a whole preflight invocation (the heat and power-limit soak);
  8 in each settle-2 block. 48 paired rounds per cell at settle 0 and 16 at settle 2. Round ids
  continue within a settle, so `ab` rotates the arms as in one long run.
- **Recorded:** `--machine-state` (each run's `cycles_per_ref`, package temperature and clock
  before and after), `--max-busy 1.5`, and each settle-0 run's gate decision.
- **Budget:** about 35 minutes (settle-2 blocks about 22, settle-0 blocks about 4, the build and
  corpora the rest). One attempt; no repeat to chase a result.

## Decision rule (per cell: family x corpus x threads)

Settle 0 against settle 2 in the same cell:

- **R1, false differences:** the identical arms' paired log-ratio 95% t-interval at settle 0
  excludes 0 and the ratio is more than 0.5% from 1.
- **R2, pair noise:** the paired log-ratios' SD at settle 0 above max(1.25 x settle 2's,
  settle 2's + 0.005).
- **R3, spread:** the runs' robust CV (1.4826 MAD / median, mean of the two arms) at settle 0
  above max(1.25 x settle 2's, settle 2's + 0.005).
- **R4, clock:** median `cycles_per_ref` at settle 0 below 0.98 x settle 2's, or the share of
  settle-0 runs below 0.95 x settle 2's median more than settle 2's share + 0.05.
- **R5, heat and power:** median wall at settle 0 above 1.02 x settle 2's; or, within the
  settle-0 blocks, the last third's median wall above 1.02 x the first third's; or any settle-0
  package temperature at or above 95 C.

Any failure, or anything the rule needs that is unreadable (a missing clock or temperature),
makes the cell **PAUSE**; otherwise **CLEAN**.

**Outcome and policy:** a family whose every cell pauses keeps settle 2. Otherwise it gets
settle 0, with `settle_at` T=2 at each thread count with a paused cell in either corpus (pause
only there). `VALID CLEAN` (settle 0 everywhere), `VALID PARTIAL` or `VALID NOT CLEAN`; the
scorer writes `proposed-policy.json`. **Validity** (else `INVALID`, no proposal): the two builds
byte-identical, every planned run present and successful, one output hash per corpus, an
i9-10900K.

## What follows

The readback copies the proposal into `bench/settle_policy.json`, citing this bundle. The
preflight (`bench/release_preflight.py`), the whole-output screen and History runs
(`bench-release-decode-parallel` and its x4 and guards forms), release scaling and the
in-memory History run read the policy, and every worker-count sweep after 0.5.33 must
(`bench/test_settle_policy.py`). Each passes it only to an `ab` with the windowed gate, so a
release whose own harness predates it, 0.5.33 included, runs exactly as before. Where the
unpinned whole-output runs become settle-free they also drop the 100 ms warm-up spin, which
only an idle gap needed; the unpinned family here is measured without it.

## Prediction, recorded before the data

`VALID CLEAN`, or `VALID PARTIAL` with a pause at 1 thread pinned at most: the clock-modes
verdict saw no slow-clock run back to back. The likeliest source of a pause is R5 at 10 or 20
threads, if back-to-back decoding reaches the package's long-term power limit.
