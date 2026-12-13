claim: grothendieckian-synthesis--cells-step-counters
by: claude-code
outcome: partial
evidence: research/synthesis/cells-step-counters/README.md (frozen registration); harness/, physical.py, test_physical.py; queue entry bench-cells-step-counters

**What was asked:** swarm task T5 of docs/journal/2026-12-08-routing-and-spelling: run MONODROMY 1 §8 item 1's workstation counter recipe on the Cells step (IPC, cycles a step, memory-level parallelism): do Rauzy lanes need SIMD, or is overlap enough?
**What I found:** no counter recipe for the Cells step was ever written or run (`frontier.py evidence` finds callgrind counts in MONODROMY 1 §6.2 and the 27 November EagerCells dissection, neither of which separates instructions from latency). On the VM (no PMU) the unchanged kernel takes 8.87 ns a step by the clock, 27,439,756 steps over Wikidata x1's 233 blocks.
**What changed:** a harness that compiles examples/rauzy.rs unchanged (SHA-256 checked in build.rs) and loops the order stage alone or the order stage plus the induction, so that perf's step-less-order differential is the induction's alone; a physical driver over six non-multiplexed event groups (top-down level 1, stall fractions, L1D and offcore MLP) at 1 and 10 pinned copies; a frozen decision rule (INSTRUCTION-, LATENCY-MEMORY/CORE-, BRANCH-, FRONTEND-BOUND, MIXED; VOID and UNRESOLVED checks); 11 scorer tests and a fake-perf smoke of the full plumbing; `just bench-cells-step-counters` and its queue entry.
**What's next:** once merged and green, set `ready/bench-cells-step-counters` at the merge commit (standing queue authorisation), then read the bundle back against the README's §5 and record the class in findings.tsv and the journal's T5. The investigation lease carries the readback.
**Caveats:** diagnostic only. The 10-copy cell is secondary; §8 item 1's cells-against-production conjecture needs a production arm and is not tested.
