claim: wide-lane-chase
by: claude
outcome: done
evidence: research/explorations/wide-lane-chase/README.md (FROZEN.md at 8eae740a before measuring; results/, tools/, research-branch.patch); branch research/wide-lane-chase f14caa09 on master 2e84279f; dead-ends row "wide-lane-chase"
verdict: stop

**What was asked:** owner tier-2 prototype (Neon A6): run 12 to 16 decoupled chase lanes at quantum 16 in the real walk kernel, checking for spills before any timing.
**What I found:**
- **The scalar kernel still spills at 12 and 16 lanes.** In both builds, the step loop has 0 `%rsp` operands at 8 lanes, 24 at 12 and 42 at 16. The decoupling holds one `u32` per lane, but 12 lane states plus the `links` base, mask, shift count and batch address do not fit in 16 GPRs. The frozen rule kills both.
- **Vector lane state avoids the spill but loses on the clock.** Here the 16 states sit in two YMM registers, two `vpgatherdd` a step. The kernel is byte-exact on Wikidata ×4: 932 tour calls and 106.27M codes, identical to libbzip2 in both builds. It also matches the control on 30 malformed mutants. Even so, its chase is 1.51–1.75× slower in every one of 7 paired rounds. Its walk is 1.116× (default) and 1.150× (aligned) at 1 worker, beyond the 8.5% floor in both builds, so the early-kill clause applies.
- **Why.** Cachegrind counts equal instructions (8.49 against 8.47 Ir a code; 16.88 against 16.86 a decoded byte). The cost is the gathers' micro-ops. On the VM, `links` fits the 2 MiB L2, and the shipped 8 lanes already run at about 2.3 cycles a code. That is both the L2 latency spread over 8 lanes and the issue cost, so the VM has no latency left for extra lanes to hide.
- Text ×4 never runs the chase on this VM by either route, so the claim's guard cannot move.
**What changed:** new research/explorations/wide-lane-chase/; one dead-ends row; claim done. Code only on branch research/wide-lane-chase. No src/, queue, gate or release change.
**What's next:** the i9 L3 regime stays open only to a scalar layout that holds more than 8 lane states without spilling. Row 136's broadword packing saved no register, so that needs a new idea, not a retry. Gather lane state is closed. Gather Data Sampling mitigation would make it worse on the i9-10900K, so no i9 recipe follows (R6).
**Caveats:** VM only (no counters, not the i9's L3 regime). One-worker wall ranges are wide (0.75–1.19). Only the gather arm's chase separates cleanly. The timers add two clock reads a block to every arm alike.
**Incidents:** none
**Utility:** 2 | Closes the "different lane-state layout" opening of row 147 for vector state, confirms the spill wall at 12+ scalar lanes on the decoupled tour, and shows the VM cannot price chase memory-level parallelism.
