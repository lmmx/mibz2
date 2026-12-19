# bench-elimination-chain-i9: the frozen confirmation rule

Claim `elimination-chain-production`; the test of
[the elimination-chain journal](../../../../docs/journal/2026-12-19-elimination-chain.md),
section 5, applied to the production port. Frozen before any data. One attempt; never rerun at
the same pin.

**Arms.** `cand` is the commit the recipe runs at (the ready tag's), `base` its merge base with
`origin/master`. `run.sh` voids the attempt unless the two differ, among the files the decoder
and the harness are built from, in `src/open/endpoint/out_scratch_flat.rs` alone. Each arm is
built twice from its own worktree: `default` and `jcc32`
(`-C llvm-args=-x86-branches-within-32B-boundaries`), toolchain 1.99.1. Cand's `examples/ab`
drives base's as `mibz2@EXE`, so both arms run under one harness, its arm order balanced over
rounds.

**Cells** (each build): `corpora/wikidata.bz2` (the pinned Wikidata corpus, SHA-256
`82f65ace…`, 431 blocks, 209,700,196 bytes decoded; the journal's "x4" is a slip for this
file, whose figures it quotes) at 1 thread pinned, 6 threads pinned (`--spread`) and 10 threads
unpinned, 16 paired rounds each; `text.bz2` (`ab gen`, scale 16) at 1 thread pinned and 10
unpinned, 12 rounds. Pinned cells hold the spinner (`--hold-cpu auto --hold-max-threads 10`),
unpinned ones pre-spin 100 ms, as the release recipes do. The settle before each run is
`bench/settle_policy.json`'s for the placement family (2 s for both today): the policy's
readback of the frozen settle-zero comparison (VALID NOT CLEAN, 17 December 2026) supersedes
the journal's `--settle 0`, which predates neither it nor its reasoning. Then `perf stat` at
1 thread on one CPU, 5 repetitions per arm and build, arms alternated: `cycles`,
`instructions`, `ld_blocks.store_forward`, `branch-misses`, `L1-dcache-load-misses` (an event
the machine lacks is recorded as missing).

**Exactness, before timing.** Every binary decodes both corpora at 1 and 10 threads to the
SHA-256 of libbzip2's decode (Python's `bz2`), and every timed run's output hash agrees
within its cell. Any mismatch, failed decode or incomplete cell voids the attempt.

**Statistic.** Per cell, the median over rounds of the paired ratio cand wall / base wall.
Peak RSS: per cell, cand's median `rss_kb` against base's.

**Rule** (`score.py`, in this order):
1. **STOP** if wikidata/1T's ratio exceeds 0.985 in either build, or if
   `ld_blocks.store_forward`'s median, where measured, does not fall (cand/base >= 1) in
   either build: the production caller's code masks the kernel's chain.
2. **INCONCLUSIVE** if wikidata/1T is above 0.980 (and at most 0.985) in either build:
   recorded, not rerun.
3. **GUARD FAILED** if wikidata/1T is at most 0.980 in both builds but any other cell's ratio
   exceeds 1.005, or any cell's cand median peak RSS exceeds base's by more than 1% at one
   thread (page granularity; the port allocates nothing) or 5% at 6 and 10 threads, where the
   blocks in flight move peak RSS run to run (114-135 MB at text/10T in one VM smoke).
4. **CONFIRMED** otherwise: at most 0.980 at wikidata/1T in both builds, every guard at most
   1.005, no peak-RSS increase.

Only CONFIRMED qualifies the merge (with the B5 record and independent review); every verdict
is recorded in a delta, and a STOP adds the configuration to `frontier/dead-ends.tsv`.

`run.sh --smoke` runs two rounds without the toolchain pin and is never evidence.
`python3 test_score.py` tests the rule on synthetic attempts.
