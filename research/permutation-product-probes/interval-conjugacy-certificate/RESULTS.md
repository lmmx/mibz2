# Execution record

The pre-data contract is commit 550c2a7c. Implementation/checker before first
execution is a0d612e9. No timings are compared and no throughput is inferred.

1. Run 1 passed all checks: 1.957455 CPU seconds, 1.974714397 wall seconds,
   12,800 KiB child max RSS. Raw stdout, stderr and resource JSON are preserved.
2. Before Run 2, the emitter was hardened to skip multiplication of an empty
   byte word (which can otherwise overflow Python's sequence-repeat index for
   an arbitrarily large empty interval). This does not change the mathematical
   rule or the finite checks. Code and receipt were committed at 974f5bef.
   Run 2 reproduced all counts: 1.828837 CPU seconds, 1.829839464 wall seconds,
   12,928 KiB child max RSS. `finite.json` is byte-identical to `run2.stdout`.

Both executions used the standard-library `resource.getrusage(RUSAGE_CHILDREN)`
after a single checker subprocess, with stdout/stderr written to the named raw
files. CPU is user+system child time; RSS is the Linux child maximum in KiB.
No `/usr/bin/time` or external dependency is needed. Aggregate measured checker
CPU through these runs is 3.786292 seconds, below the 300-second bound; both RSS
peaks are below 256 MiB. The raw finite records contain the exact SHA-256 of the
contract, executable and checker at each execution. The run records are retained
rather than replacing Run 1 after the defensive empty-word change.

Disposition: exact operation and sharp representation-specific obstruction.
No frozen arm failed; no real-corpus or decoder timing has been attempted.
