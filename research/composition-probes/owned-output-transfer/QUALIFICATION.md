# Fresh contiguous output on an i9-10900K

**Undispatched research proposal.** No workstation row, tag, CI trigger, approval,
production edit, merge or release. The only possible favorable verdict is
REVIEW. This is a diagnostic comparison, not an adoption or a 10 GB/s claim.
The local confirmation in CONFIRM.md controls which arms are eligible.
Only a separately authorized future physical test could supply i9 evidence.

## Fixed implementation and controls

Use the research branch containing this file. The release source is
cb1d3f1beb1ce35c269798c526f4488a40e6f488, tree
d5dde8bbe19f628e9aa7d9756bcc86975d3fe31b under src. Four arms
measure unchanged base, ring, coverage and their actual composition.
Use the source identities in sources.json. No frame-pool patches, CPU
dispatch overrides, BWT changes, persistent workers or recycled outputs.
No single-arm improvement licenses the combination. Refuse changed source,
unknown counters, missing or reordered rows or mismatched executables.
No alternative allocator, special page policy, PGO, CPU target or affinity
tuning. Rust 1.99.1, default release and 32-byte JCC alignment only.

One fresh process reads the compressed file and calls public
`decode_parallel(&input, 10)` once in the timed bracket. This includes
construction, threads, placement, CRC, all validation, recovery and
return. Each Vec stays live through a byte-for-byte and exact EOF comparison
with a separately built reference, then is mutated and dropped. Drop after
verification is reported separately. Constructor counters **never** appear
in physical timing builds. The untimed direct check in each layout calls
the real admission function, requiring ten workers on x4, x1, d1200 and
trail and a successful attempt on every guard. A public timed call still
pays for any natural fallback. There is no claim that a separate check
can observe which path a later call took.

## Execution boundary

Inside this directory, for a local rehearsal, with paths outside the
checkout and a new input and build directory, run

```sh
bash prepare.sh /tmp/transfer-inputs
bash build-release.sh /tmp/transfer-builds
bash run.sh rehearse /tmp/transfer-inputs /tmp/transfer-builds
python3 -B test_score.py
python3 -B ownership.py
```

Preparation needs Python >=3.11 with bz2, git with the pinned src and
bench-data 21f17ee6f953542e4b5af5fb3642739f47c90245 objects present,
tar, patch, lbzip2, Cargo's locked dependencies cached and the pinned
toolchain. Corpus construction uses the repository windows and cut
examples. manifest.json fixes compressed and decoded SHA-256 and lengths.
Both preparation and release builds are outside the test. Use Linux.
Rehearsal exercises executables, byte comparisons and mutations. It
cannot issue a hardware verdict.

The proposed physical entry is the same run.sh with mode i9 on the idle
target with 20 CPUs available, quota unlimited, base pages 4 KiB,
THP madvise, unmodified system allocator and working uncore perf.
It runs locally only. No dispatch or upload is implemented. It produces
one new directory and tarball in target/owned-output-transfer. Replay
the archived score with `python3 score.py run/rows.jsonl` from the
extracted attempt. Preserve incomplete data as invalid. One attempt,
no adaptive extension. Budget 90 minutes after preparation, stop if
the budget is exhausted.

## Decisions before any target data

Full rules are executable in score.py and fault-injected by test_score.py.
Gate first. 12 rotated rounds on x4 and trail in the default layout.
Collect systemwide uncore_imc/data_reads/ and data_writes/ on an otherwise
idle machine using acknowledged perf control FIFOs. Require both counters
positive, in known units and at least 99% enabled. These are whole-system
counts between the acknowledgements, not process-private bytes. Faults are
the process's minor faults from /proc/self/stat, with small bracket overhead.
No major faults. The first stage can close each candidate independently.

* Ring requires the upper 95% limit of x4 paired read differences below
  zero (A2's prior STOP), mean total traffic down at least 32 MB and mean
  faults down at least 750. Forecast less initialized storage but real risk
  of higher reads when scratch no longer gets a sequential fill.
* Coverage requires the upper traffic-difference limit below zero on trail
  and mean faults down at least 4,096. No prediction of a benefit on x4.
* Joint must pass both gates. A failed gate is STOP_AT_GATE and that arm
  has no timing grid.

Time only surviving arms against base, all permutations, rotating the
layout order. 48 rounds per layout on x4 and 24 on each of the other
17 inputs. Guards include h06, d1200, the six prior small-file guards,
a tiny-member burst, actual and decoy growth. Use two-sided paired
Student intervals, first averaging log ratios of the two layouts within
each round. Memory uses the worse layout median of paired VmHWM ratios.
Report each arm independently. Intervals are descriptive per comparison,
without familywise or adoption significance.

Require a pooled geometric mean <=0.99 on x4 for ring, <=0.98 on trail
for coverage, upper bound below one and both layout means below one on
the corresponding file. Joint needs both. On every file, peak >1.05 or
a slowdown resolved above one with mean >1.015 stops the arm. Include
every failure. No dropping pairs, tuning on guards or substituting
another method. An unexpected result requires a fresh proposal.

## Execution review addendum before any physical data

Use clean build and input directories. The first local rehearsal exposed
a Cargo target collision, recorded in [BUILD-CHECK.md](BUILD-CHECK.md).
The corrected builder isolates every arm and layout. At both build and
execution check all 16 executable hashes for uniqueness, including the
audit binaries. The release checkout must still have the pinned src tree.
Record a separate build on the eventual i9. Hash values can depend on
the build path. In this VM, all 18 inputs requested from the baseline
with the 10-worker **forced** probe completed, including direct shape 10
on x4, x1, d1200 and trail. This says nothing about host admission.

```sh
python3 -B test_gate.py /tmp/transfer-builds
bash stress.sh /tmp/transfer-builds /tmp/transfer-stress
bash refusal.sh /tmp/transfer-inputs /tmp/transfer-refusal
bash residency.sh /tmp/transfer-builds /tmp/transfer-inputs /tmp/transfer-snapshots
```

These are local review procedures. The fault-injection build intentionally
has a different source digest and cannot serve as a qualification arm.
The gate test supplies synthetic FIFO replies. The residency probe reads
smaps **after** return while the allocation is still alive, before reading
the reference. It records no elapsed time.

On the physical runner the full public schedule can have at most 3,888
calls beyond the separate audits, including 144 admission checks, 96
counter samples and up to 3,648 timed calls. Test every row at collection
and replay. Capture perf CSV separately from diagnostics. Hash binaries
outside the paired grid. Keep machine.json, audit.txt and rows.jsonl
under run/ and the copied files beside run/. Replaying the score requires
this full archive layout. Rehearsals, unidentified executables and a
partial archive fail closed. A gate STOP is valid without any timings
for that arm. The mock archive test covers all arms passing and corrupt
metadata, as well as every possible subset of gate passes and the
higher-reads failure even when total traffic drops. No effect-size bar
has changed.

The final local rehearsal covers **every** fixture for each of eight
executables, with the forced route and the public test's 10-worker
request. Smaller shapes are allowed on the same guards as in physical
admission. All 144 local rows stay in rehearsal.jsonl. They cannot be
scored as public calls. All 18 compressed files and references were
regenerated from the specified objects and reproduced the exact
manifest digest.
