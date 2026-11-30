# Pinned 7- and 9-thread trims on the physical i9-10900K

Frozen before timing. The adoption decision concerns the default decoder when its
existing measured-i9 predicate admits one logical CPU per core on exactly the requested
cores. At 7 threads use 6 lazy workers with the existing scaled window, and at 9 use
7 lazy workers. The 5-thread dispatch, general lazy threshold, unpinned policy and window
formula stay as at the base. PR #1282's STOP on its broader schedule stands.

## Pair and inputs

Pin the PR head with its ready tag and pass its exact 40-digit master merge base as
`--base-ref`. The decoder inputs may differ only in `src/parallel.rs`. Build the default
release `ab` for each commit in a separate target directory with the repository's pinned
compiler, baseline flags and no release profile overrides. Binaries must differ. Use
all ten physical cores and twenty logical CPUs available, unlimited CPU quota. Pinned
runs use the bench's one-CPU-per-core spread at the requested count. Unpinned runs have
the entire machine available. The dispatch table, observed at each revision, must differ
only at pinned 7 and 9. Archive workers, window and kernel for each arm before timing.

Use the existing Wikidata x4 byte stream (compressed SHA-256
`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`) and the
base harness's text, records and random inputs at scale 8. Check each arm against
libbzip2 length and SHA-256 before timing, and validate every timed row's output
length, hash and successful termination. Use 12 paired rounds, six in each order
per cell, deterministic shuffled cell order, 100 ms prespin, 2 s settle and 1.5 busy cap.
Report paired geometric mean wall ratios and 95% t intervals, median peak-RSS ratios
and both arm medians. Ratios are head/base.

## Decision

* Wikidata pinned 7T requires wall ratio ≤ 0.75, median head wall below pinned head
  6T, and peak RSS ratio ≤ 0.45.
* Wikidata pinned 9T requires wall ratio ≤ 1.02 and peak RSS ratio ≤ 0.92.
* At each changed count (pinned 7 and 9) for each of text, records and random, require
  peak RSS ratio ≤ 1.05 and reject a wall ratio above 1.03 when its paired 95%
  interval lies wholly above 1. These guards exercise the new dispatch.
* Report Wikidata pinned 4, 5, 6, 8 and 10 and unpinned 4, 7, 8, 9, 10, 12, 16
  and 20 as the dispatch-identical null. Their ratios do not decide adoption.
  Keep the CI paired bench, byte-exactness checks and all ordinary integration gates.

PASS requires every gate. One valid failing run means STOP for these two trims as a
unit. Invalid host, pins, dispatch, bytes, balance, binary identity or missing rows
give no adoption verdict. Obtain independent C6 scrutiny before queueing. The
previous bundle measured both cells with other decoder changes. Neither that result nor
a VM replay identifies their wall and RSS against the current default; the target-only
policy needs this paired i9 run. A valid STOP leaves the current default in place.
