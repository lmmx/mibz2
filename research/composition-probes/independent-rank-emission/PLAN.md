# Independent whole-output writes from v0.5.42

Opened 2027-01-01 13:18:55 UTC. Branch `research/independent-rank-emission-0542`.
The root is a notebook based on ba2d6e67ab9f362c52b5d8911000ed281efe24a3.
Every arm starts from an archive of the actual Rust and Python release
139e39d32f452fc86df4fcc0b93f2b9b2301da32. The decoder, manifest, lock and toolchain
are unchanged between those commits. Only experiment patches below this directory
apply to that archive. No change to the checkout's decoder, no composition with
external candidates, no submission, release or default change.

## Measurement contract fixed before the first variant

* Primary question per step. Does it remove work and accelerate a fresh end-to-end
  `decode_parallel` on Wikidata with independent final slices? Check every byte
  against libbzip2 after stopping the timer. A new process per arm per observation,
  input loaded first, free after timing. Capacity, all decoder allocations,
  construction, writes, speculation, checksums and joining are charged. Record
  wall ns, process user/system ticks, faults and peak KiB before verification.
* Xeon Platinum 8573C VM, quota four, affinity CPUs 0–3 on a five-CPU guest.
  `whole/4` uses the release's recalibration override (`Machine::of(4,2,20<<20)`
  with `with_general_from(1)`) to reach the same algorithm. `native` retains
  real dispatch. `direct` uses the public research entry to check refusal and
  to isolate single-worker service. `stream` and `memory` use ordinary Read,
  retaining the bytes for comparison. No equivalence of VM rates to i9 throughput.
  Rust 1.99.1, --locked --offline --release, same defaults and fat LTO. D is
  default, J LLVM branch alignment 32 for fused+jcc+jmp. Check objdump on
  both arms before scoring. Avoid simultaneous build and timing.
* Screen each standalone step in both layouts. At least 8 paired rounds per
  performance cell, seed and raw order retained. Alternate AB/BA in balanced
  blocks. Use median paired candidate/base time and a two-sided 95% percentile
  bootstrap of whole pairs (10,000 replicates, fixed seed 4201). Keep outliers.
  Descriptive intervals only. Missing data cannot win. Stop a broken run,
  retain its evidence and require a repair before a fresh complete grid.
* Initial screen per arm unless superseded prospectively in its own forecast:
  12 pairs per layout whole/4 wiki ×1, 8 pairs per layout whole/4 h06 (a
  distinct 12 MiB input window), exact x4 plus all six ordinary guard files
  and error differential. A step with both primary ratios below 0.98, or a
  separately registered mechanistic discriminator, earns confirmation.
  Smaller observations are leads only. Never promote an unmatched layout.
* Confirmatory gate, frozen candidate against its parent. Fresh 24 pairs
  per layout ×4 whole/4 and 12 per layout ×1. Require both ×4 medians
  <=0.95 with both interval upper ends below one for a material gain.
  A smaller independently confirmed step (both below 0.98, both upper ends
  below one) needs a priced complementary path and is labelled separately.
  Compare h06, c00, c04, text, records, random, pattern, onebyte and runs,
  native, sequential and streaming guards. Hold on any >1.5% significant
  guard loss, >5% primary CPU or RSS growth, unchecked code, parity
  mismatch or unbounded memory. Retain any unconfirmed arm separately.
* Combined proposals require four corners (base, A, B, AB) with all corners
  in every randomised round. Record direct and conditional ratios and
  log interaction log(T0*TAB/(TA*TB)), resampling whole rounds. Do not
  add paper estimates or combine failed arms. Review precedes physical work.
* Time limit 2027-01-02 13:18:55 UTC. Per comparison at most 30 minutes of VM
  execution, at most 24 distinct paid proposals. Reassess at ~60 minutes
  since the last substantive advance, stop by 90 without concrete priced
  prospects. Administration, repeats and implementation alone never reset
  the clock. A separate reliability issue from A2 remains outside these arms.

## Evidence at entry

January journal and readback at ba2d6e67, A1 c9f3707c, A2 82fe6e7a,
C4 880a799e, B1 2e08d9e7, B2 be1aff95, #4232 1812689a.
The 0.5.42 [physical calibration](../../cost-map/calibrations/v0.5.42/calibration.json)
prices ×4 at 103.973 ms, 1,002.013 CPU ms, 9.637 active cores. The target
is 83.880 ms. The old ideal-parts matrix and 17 planner entries are stale.
Kernel samples in spelling and chase alone are 210.66 CPU ms. Keep them
paid. User spelling 167.57, chase 138.73, induction 118.11, wiring 97.29,
remaining rank front and pass one 38.70 CPU ms. Dispatching existing code
better alone has little room. Branch slot percentages cannot be cashed as time.

The latest available [critical-path run](https://github.com/lmmx/mibz2/tree/e2cf77b8d3babc5b8cfe2b622fd3d3f693067f83/critical-path)
has SHA-256 687508fd31a4f4295482ae1395b010053a8f764f70a514cff4eba023fc6cfb0d.
Its frozen score is PARTIAL. Whole ×4 W10 104.6 ms. On c04
adding 74.8 worker ms costs 5.9 [5.4,6.7] ms at W10 whole and
0.5 [+0.2,0.6] ms on stream.
Use 0.079 wall ms per worker ms as a local sensitivity alongside 0.10 for
ideal conversion. A positive injection on another file is not a speedup.
Five percent takes about 52–66 CPU ms. The 29% refusal intervention's
13.9 ms saving on c00 is real and matters for the guard. #3935 already
investigates admission and the primary has zero such refusals. Keep its
policy unchanged. The live span rescue, sparse route, in-memory front and
high-expansion work all stay outside this investigation.
