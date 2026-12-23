claim: decoder-composition--epoch-edge-scratch-ownership
by: claude-code
outcome: done
evidence: research/composition-probes/epoch-edge-scratch-ownership/ (PROTOCOL.md frozen before each timing, results/), row in frontier/dead-ends.tsv

**What was asked:** which costs of `decode_parallel`'s direct route come from its schedule and ownership rather than from work, and whether changing them pays.
**What I found:** the schedule is at its limit. Freeing scratch in the workers stops at its ceiling: a free release is 1.005 [0.991, 1.020] on x4. A perfect order of blocks on 10 workers saves at most 0.7% on x4, 0.5% on distinct blocks, 1.8% on x1 (replayed from traced block times). Retained programs are too small to overflow the i9's L3. Fresh pages slow only the emit half (1.579), not the plan half (1.005).
**What changed:** the investigation's directory and one STOP row. No `src/`, queue or release change.
**What's next:** on the i9, MTF to chase cost 490 M more cycles on the direct route than on the stream route, about 10 ms of a call, unexplained. Add a kept-destination direct arm to `bench-stage-counters-i9`; not queued, the queue file is held.
**Caveats:** a VM with a 2 MiB L2 and no PMU. The 10-worker figures are a replay without contention. The i9's 2-3% faster first calls with kept scratch are still unexplained.
**Incidents:** none
**Utility:** 1 | closes whole-block rescheduling with a number and leaves one priced i9 question.
