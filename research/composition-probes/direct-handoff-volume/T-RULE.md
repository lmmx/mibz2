# T, keep the discovery workers until the first epoch joins

26 December 2026, after the [ledger](LEDGER.md), [prices](PRICES.md)
and the [S counter decision](S-COUNTS.md). Frozen before implementing T.
All times below are forecasts.

## Evidence and question

`frontier.py evidence` searches included worker reuse, scoped, pool
launch, scan team, reuse scanner, thread creation, launch latency,
thread startup and thread spawn through `be7249100`. See
[the earlier coupling account](../../../docs/journal/2026-11-27-explore/eight-worker-coupling.md)
and the closed “8-worker coupling gap” row of `frontier/dead-ends.tsv`.
The 1.22 ms thread launch there was the start of a streaming decoder.
The authors rejected coupling as an unowned 3% opportunity. Neither its
latency nor its first-chunk wait measures the current path. This test
prices a second launch at well below 1%. No stream, initial input window,
small-block, cache affinity, persistence across calls or page policy
experiment.

In `placed/contiguous.rs`, `candidates` builds one group, returning all
its vectors to the caller, then `Decode::epoch` starts a new group.
The exact scan, merged order, shape decision, allocation, priorities,
window, first touch, individual kernels, validation and fallback can
stay in order if each scanner waits once after returning its vector.
A ten-place public call can gain nine thread starts and nine joins. The
critical risk is paying as much to release the existing threads and
giving the last few jobs a worse schedule.

## Intervention

A separately staged, safe Rust arm on `935239c7`, no S changes. Borrow
the destination, the existing level and bit slices and the original
number of decoders only inside one scoped group. A worker returns its
stripe once, drops its completion sender, then either gets one assignment
or observes its channel closed. The caller must own all setup, take its
original share, and release surplus scanners. Use bounded communications.
No index retained, no change to `decode_parallel` or the thread limit.
Keep the growing-output path with its existing later epochs. Check every
exit before and after publication, including partial launches. No work
handed out before all offsets are known. No unsafe code or newer library
requirement than the crate MSRV.

## Local comparisons and falsifiers

1. Require exact bits, end, level, CRC and lengths for every block, and
   every output byte against the independent raw buffers. Include all
   ten [input records](results-S/manifest.txt), the precommitted public
   matrix, quota-independent machine fixture, forced direct, growth and
   refusal, and all 2,084 mutations. Compare error kind, bit and block,
   and successful mutated bytes. Check fresh success after failure.
   Reuse previous **control** outputs where the library, layout and input
   digests agree. Include the untouched 3,532-block transfer check. No
   selection or retuning on that outcome.
2. Rust 1.99.1, locked release default and JCC32, compare hot machine
   code and verify the same roles, no kernel replacement. Run the library
   suite at the VM's consistent four-CPU mask plus the separate ignored
   ×4 witness. Include tests of thread creation refusal, incomplete scan,
   cancellation during handoff, failing setup, changing width, panic
   wakeup and full growth. A hang, data or error mismatch, lost plan or
   repeated work, excessive workers or a changed hot kernel blocks the
   experiment. A diagnosed harness error gets a documented correction,
   never new draws to change a measurement.
3. Use actual thread identities at scan, epoch entry and caller, bounded
   transfer counts, and individual plan / finish identities, with an
   uninstrumented public run separately. Forced 1 and 8, public 10 and 20
   on ×4 and the 256-block distinct prefix. Include 10 requested on the
   other files, a 4 KiB first reservation to force multiple epochs,
   a case with fewer blocks than workers and one where the shape rule
   caps width. Predict one plan and finish each, and at ten on ×4, 1,724
   of each with one epoch. At width W, first-epoch active D and E epochs,
   predict W−1 + E(D−1) starts in the control, W−1 + (E−1)(D−1)
   in T. All first-epoch workers in T should be scanners. In the control
   only the caller returns, even if the OS recycles its thread numbers.
   Validate using Rust `ThreadId`. No timestamps or rates on this VM.

## Price and decision

On ×4 and the long distinct file, predict 18 background launches down
to 9. Price 0.690 ms gross at nine starts. Charge 4 µs for each bounded
channel, 1.1 µs for each report and receive together, 10 µs for each
release including waking and possible retirement. At W=10 this gives
10×4 + 9×1.1 + 9×10 = 139.9 µs. Include a possible lost wake, scheduling
or migration penalty as a sensitivity by doubling this price. Count
operations in the implementation, including closures on surplus workers.
Charge any additional communication, vector copies or allocations. No
credit for better affinity or cooperative scheduling. Channel costs and
saved launch latency are unmeasured assumptions.

Keep a separate workstation proposal only if the correctness checks
pass, all nine duplicate launches disappear on ×4 and the held-out transfer
cell, no new per-job synchronization, scratch multiplication or unpriced
copy appears, and the double-cost case retains at least 0.30 ms net before
discount. Forecast 125.308 ms (0.9963 of reference after the same
discount), stream cells unchanged. Only a reviewed, pre-registered i9
comparison can decide wall time. Freeze that separately if justified.
If worker creation is cheaper or release costs more, close T and take
the independent serial admission price D.
