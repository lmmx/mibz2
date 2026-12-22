claim: none
by: claude-code
outcome: prepared
evidence: research/explorations/long-visit-residual/pmu-i9/ (PREDICTIONS.md frozen at 51d34a00, run.sh, pmu_run.py, score.py, test_fifo.py, QUEUE.md), .just/long-visit-pmu-i9.just, docs/journal/2026-12-22-long-visit-residual.md "Round 3"

**What was asked:** prepare the small registered i9 PMU split on the actual 0.5.35 spelling kernels, with distinct blocks, to replace the stale LONG coefficient and test the control-flow explanation; account fresh-page cost apart from #3884 and the output-memory claim; close and merge the research if no worthwhile paid improvement remains. No production changes.

**What was done:** recipe `bench-long-visit-pmu-i9` (default, jcc32 and 0.5.34 builds of the v0.5.35 source in a throwaway copy; x1 and distinct c00, c07; seven streams; seven counter groups, at most three programmable events each; warm pass and a separate fresh-mmap pass) with twelve predictions and a frozen three-way rule committed before any run. Validated on the VM: scorer self-test of all three verdicts, fake-perf protocol test, exactness of all blocks in three builds, a reduced end-to-end dry run (UNMEASURED without a PMU). STOP rows unchanged.

**Decision rule:** `Cw = 4 x 1,708,051 x (fix64 - sorted64) ns / 10 / 143.6 ms` times the measured warm-to-fresh transfer; below 5% on x1 and both chunks: close and merge #3877; otherwise name a candidate through the constructor-first gate; if P1, P4 or P5 miss the control-flow account is rejected.

**Not done:** no i9 run and the row is not queued (the exploratory lane needs a queue claim on master naming the recipe; exact claim and row in pmu-i9/QUEUE.md). Track T evacuation and settle stay unmeasured. No provisioning arm: #3884 and the output-memory claim own those. #3877 stays open until the bundle is read.
