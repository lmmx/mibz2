# A direct decision can skip 124 reads once

[Local decision](D-RULE.md) at `b503336d8` ·
[Patch, fixtures and reproduction](admission/README.md) ·
[Cost on later calls](D-ORDER.md)

**D passes its local screen.** It simplifies a serial step before the
first block is found. At two microseconds per saved read, the specified
adverse price is (124 × 2 − 10) × 0.8359 = 198.94 µs, above the 180 µs
floor. Retain the frozen 0.393 ms adjusted cold forecast on ×4 and
0.125 ms on a cache hit. No time was measured. These are small effects
relative to [the spread of pairs](RESOLUTION.md). S remains the only
workstation registration.

## What the decision reads

The all-online fixture has a single shared hierarchy, twenty logical
CPUs, ten physical cores and unlimited quota. The table is for the
direct decision **alone**. The last column is a fresh decision followed
by a full snapshot in the same process. Counts are file reads in the
fixture. Both paths made the same number of directory checks.

| Request | Direct workers | First, original → D | Hit, original → D | Saved with full snapshot |
|---:|---|---:|---:|---:|
| 1 | declined | 0 → 0 | 0 → 0 | 0 |
| 8 | declined | 214 → 90 | 49 → 8 | 41 |
| 10 | 10 | 214 → 90 | 49 → 8 | 41 |
| 20 | 10 | 214 → 90 | 49 → 8 | 41 |

The 124 and 41 predictions held in both layouts, including the
difference when a full snapshot follows. The four directory checks
remain whenever this fixture needs the quota. The 113 fixtures
yielded 16,272 identical decisions per layout, 84 eligible. Tests
included missing and invalid facts, overrides, live changes of the
allowed list and quota, and subsequent full snapshots. The target and
quota reads matched the independent traversal in order.

The public call includes the fallback if the attempt declines. In the
[ordered public experiment](D-ORDER.md), an eight-thread call right
after a ten-thread call cost 42 **more** reads. A process that
eventually needs the full machine facts gives back 83 once. D makes
no extra fact persistent, but deferral changes the observation time
for those facts. The stable-topology assumption still matters. A
transient failure of an earlier machine-wide read need not coincide
with a later one. No claim of identical snapshots under races.

## Coverage per layout

Both builds used the repository's locked Rust 1.99.1 toolchain. The
library and tests also compiled with and without default features.
The nine selected opcode sequences agreed within each layout. Their
addresses can move.

| Evidence | Default | 32-byte aligned branches |
|---|---|---|
| Decisions, suites and public hashes | [log](results-D/public-default.txt) | [log](results-D/public-jcc32.txt) |
| Filesystem and block comparison | [log](results-D/fs-default.txt) | [log](results-D/fs-jcc32.txt) |
| Nine kernels | [disassembly summary](results-D/assembly-default.txt) | [disassembly summary](results-D/assembly-jcc32.txt) |

* The ordinary matrix matched [the original](S-CHECKS.md) in all 34
  cases, including forced growth and refusal. Its machine override
  bypasses the filesystem. To exercise the actual shortcut, both arms
  also ran with file answers injected and no machine override. The
  ten inputs at 10, and ×4 again at 20, agreed on **7,890** ordered
  block records and 5,069,165,614 output bytes per arm. This includes
  3,532 distinct blocks and the shorter held prefix. The additional
  shaped ×4 calls at 1 and 8 matched every byte separately.
* Both approaches matched the 2,084 mutation and follow-up records,
  including the exact error, block and bit for 2,026 failures and
  25,063,383 payload bytes for 58 successes. Across this stream the
  filesystem fixture went from 284,711 to 199,267 file reads, with
  16,444 directory checks in either arm. No extra credit for errors.
* The native policy assertion reproduced the control's
  `5 cores of 4 CPUs` with this host's affinity and quota. With the
  consistent four-CPU mask the suite passed 344 tests including two
  decision tests, with seven ignored as usual. The separate ×4 program
  witness and all four CPU identity guards passed. No expectation was
  weakened.
