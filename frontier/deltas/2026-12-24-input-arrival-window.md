claim: decoder-composition--input-arrival-window
by: claude-code
outcome: done
evidence: research/composition-probes/input-arrival-window/ (README.md, results/, read.patch), base 37155579 with 53908716

**What was asked:** raise the streaming reader's release-scaling throughput by removing an avoidable cost between input arrival and output.
**What I found:** the scanner waits about 3.3 ms for its first input on the VM. A 256 KiB first chunk, read while the decoder is planned, brings the first decoded bytes 2.4 ms sooner. The whole call is 0.990 [0.982, 1.003] over 500 pairs, which misses the rule written beforehand: **STOP**.
**What changed:** the record and one dead-ends row. No `src/`, default or queue change.
**What's next:** the window copies, the larger cost on the same thread, are with `scanner-adaptive-seam-composed`.
**Handoff:** no pull request is open, by the owner's instruction not to wait for CI. Still to do: open one from the head of `claude/project-thread-4ktqlw` and squash-merge it under the ordinary gates. Against master it adds records only: this delta, one dead-ends row and the investigation directory. No i9 run or review is owed.
**Caveats:** one shared 4-CPU VM at 4 threads, where the workers set the time. Not measured on the i9, where the scanner does from about ten threads.
**Incidents:** none
**Utility:** 2 | prices the start of a streaming call and leaves a tested patch for callers who need early bytes.
