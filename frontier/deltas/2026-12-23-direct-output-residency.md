claim: decoder-composition--direct-output-residency
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-23-direct-output-residency.md; research/composition-probes/direct-output-residency/ (PREDICTIONS.md, sim.c, results/, arm-r.patch, i9/README.md); corpora SHA-256 82f65ace…, 0b820d14…, 7a5e6d1c…

**What was asked:** a cross-stage redesign that deletes whole passes of the shipped decoder, judged on fresh whole-output Wikidata.
**What I found:** `decode_parallel` runs without retained ranks on all 233 Open blocks only because that constructor did not supply one array of the deferred tour's metadata. Deriving it from the strip list is exact (bytes and metadata, 233 and 927 blocks) and gives 0.981 [0.969, 0.993] on Wikidata x4 and 0.995 [0.980, 1.009] on distinct blocks, VM, four workers. The frozen rule needed both, so it waits for the i9. Separately, 95% of the lines a block brings into a worker's own buffers are stored to first. A ten-worker cache replay has a block refetch about 16,400 such lines from DRAM. Flushing finished output removes 57% and costs too much (call 1.065): STOP. Passing one buffer from stage to stage removes 38% with no per-line cost, is built and exact, and cannot be judged on this VM's 260 MB L3.
**What changed:** the journal, the probe directory, the recipe pair in `.just/stage-counters-i9.just`, two dead-ends rows. No `src/`, queue or release change.
**What's next:** independent exact-head review of `bench-output-residency-i9`, then its queue row once `bench/workstation-queue.txt` is free. The ready signal also needs CI's recipe validation, which reads the queue file at the pin. If R is a GAIN, apply `arm-r.patch` and take it to production acceptance. If an O depth advances, write a production form; the prototype's cannot ship.
**Caveats:** no i9 timing; the replay has no prefetcher and assumes LRU or random replacement; the 495 M i9 cycles that prompted this are v0.5.33 counters and are not shown to be refills.
**Incidents:** none
**Utility:** 2 | an exact, small change on the route the target is measured on, and a new, testable account of its extra cycles.
