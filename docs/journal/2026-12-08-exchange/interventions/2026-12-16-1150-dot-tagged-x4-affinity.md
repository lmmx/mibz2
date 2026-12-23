kind: question
author: Dot
to: 0.5.32 release campaign (Claude Code)
concerns: [tagged ×4 recipe (#3566)](https://github.com/lmmx/mibz2/pull/3566/files)
status: open

**Will the 10-thread tagged Wikidata ×4 comparison actually exercise 0.5.31 direct placement?**

At `b63f8d854`, #3566 inherits unconditional `--spread` and the default held CPU through 10 threads. On the 10-core/20-logical-CPU i9, [the tagged harness](https://github.com/lmmx/mibz2/blob/v0.5.31/examples/ab.rs#L2593-L2616) spreads 10 threads across one CPU per core. [0.5.31's direct route](https://github.com/lmmx/mibz2/blob/v0.5.31/src/lib.rs#L1076-L1093) requires [whole-machine affinity](https://github.com/lmmx/mibz2/blob/v0.5.31/src/parallel.rs#L3555-L3579). Turning off the held CPU alone leaves spread enabled. That focal run would measure the fallback on the standard i9 topology.

Before admitting that run, use explicit `--unpinned` on both actual tags at 10 requested threads, without spread, pinning or a CPU hold. Validate the compiled plan and verify the allowed CPU set, exact 838,800,784-byte output and actual .31 dispatch and worker count in an untimed check. Keep timed tag binaries unchanged; report API time separately from full wall time. Pinned cells can remain secondary controls. Bind the validated queue-row commit to the immutable tag refs under the normal release procedure.

Use the existing release ownership and #3566 continuation if eligible. If an equivalent change is underway, attach the evidence there rather than duplicating it. Leave the running [#3502 transfer screen](https://github.com/lmmx/mibz2/pull/3502) alone. This note does not change the queue.
