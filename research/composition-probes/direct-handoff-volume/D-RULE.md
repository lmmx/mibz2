# D, read only the facts needed for direct admission

26 December 2026. Frozen before implementing the third and last candidate
from [these prices](PRICES.md). No physical result yet. S qualified on
work counts, which rules out the conditional variant L in this set.

## Question and scope

`frontier.py evidence` through `1e842bc17d6d` included
`whole_output_workers_here`, `Machine::here`, `target_topology`,
`cpu_quota`, topology cache, direct eligibility, affinity discovery and
serial admission. `MachineCache` documents how reading sysfs cost
0.5–1 ms on an older four-CPU runner (#537). That is motivation to
count operations, never a timing for this workload.

At `935239c7f9ea`, `decode_parallel_direct` asks for a complete `Machine`.
After the cheap guards, `whole_output_workers` consumes only its target
and quota. Preserve the exact guards, overrides, target read including
all per-CPU and cache-level agreement checks, and ancestor quota walk.
Remove `physical_cores_of`, `cache.l3` and `cache.machine` from that
one admission. Keep the current last-affinity cache keyed by the freshly
read allowed list. No new caching, no inference from the per-core count,
no identity check, no policy change in the reader or public functions.
Keep this independent of S and T. Use safe Rust on a private tree.

Machine-wide facts that would have been primed at this call can instead
be read when a later user needs them. At fixed files the result must
match. Changes in affinity and quota between calls must be observed.
There is no atomic snapshot across files in either arm. In particular a
machine-wide read that was temporarily unavailable could now be first
attempted at a different time. Record this if D survives.

## Predictions

* Use the repository's `Fs` interface to count file reads and directory
  checks in order, with separate cold and warm caches. On an all-online
  ten-core, twenty-logical-CPU Linux fixture with the complete hierarchy,
  expect **124 fewer reads** on first entry at requests 10 and 20. The
  components are 1 status + 40 IDs, one global cache size and 2 lists +
  80 per-CPU facts. On a hit expect **41 fewer**. No directory checks
  saved. On a warm mask change expect the original refresh in both arms.
  Count reads at 1 and 8 too. One skips all reads and eight inspects
  this target then declines. Credit no deferred machine-wide reads if a
  following path takes the full snapshot. Predict a net 41 saved in that
  two-call sequence on this fixture. Never charge a saved read twice.
* At every fixture and budget the selected workers or refusal should
  match the original implementation. Vary topology, quota and allowed
  CPUs, missing and malformed facts, hot and cold discovery, kernel
  flags, thresholds, plan and machine overrides. No reads under a cheap
  rejection or full override. Require the same live target and quota
  reads on every eligible call, including when a cache entry exists.
  Check later full snapshots too. Test default and no-default-feature
  compilation, plus the usual identity guard.
* Use both locked 1.99.1 release layouts and the [same checks](S-HARNESS.md)
  against the original source. Inspect generated machine code for changes
  in the block kernels. The uninstrumented matrix uses `with_machine`,
  which alone bypasses the proposed shortcut. Also exercise the actual
  discovery branch with a private filesystem fixture, no `with_machine`,
  for all ten valid files and all 2,084 mutations. Compare every byte and
  all original block records, including the distinct transfer, and exact
  public errors or successful mutated bytes. Include widths 1, 8, 10, 20,
  forced growth, refusal, four-CPU library suites and the ×4 witness.
  Reuse prior control records where source, compiler, layout, route and
  inputs agree. No times on this host. A harness error can be corrected
  transparently, preserving the failure and any measured cells.

## Decision

Price a saved read at 3.9 µs, with an adverse case at 2 µs. No credit
for avoided parsing or reduced lock traffic. Charge 10 µs for control
changes and retain the same 0.8359 composition discount. For the first
call keep the original rounded 0.48 ms gross, 0.393 ms adjusted forecast
(125.375 ms, 0.9969). For a hot affinity expect only 0.125 ms adjusted.
A complete deferral to a following path earns at most the latter. The
0.99 ms price ceiling assumes 8 µs per read. These are sensitivities,
not latency estimates from a trace. A prewarmed decoder in the timed
process would invalidate the cold price. Check the harness for that.

Any changed decision, new stale read, error, output, lost coverage or
changed hot kernel blocks D. Require all checks plus at least 120 cold
and 40 warm reads saved on the stated fixture and at least 0.18 ms
adjusted in the adverse cold case to keep a workstation proposal.
A separate pre-registered, independently reviewed i9 decision would
still be required. No repeat of a physical comparison.
