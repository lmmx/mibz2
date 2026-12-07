claim: dense-anchor-crossover
by: claude-code
outcome: partial
evidence: #2428 merged 1bed2f389ab0af1b38ea51362e5dea357ea3abb0; #2566; #2567 (queue row); ready/bench-dense-anchor-crossover at 1bed2f389ab0af1b38ea51362e5dea357ea3abb0 (verified by ls-remote); continuation dense-anchor-crossover--read-physical

**What was asked:** owner's 6 December preference: replenish the stranded workstation with useful physical experiments, completing to a reviewed green exact pin, verified ready signal and integrated queue entry.
**What I found:** #2428 (dense-anchor architecture crossover) was green and awaiting independent review; the queue's comma-split `args=` could not invoke its panel, and a noisy research cell would have failed the release crossover.
**What changed:** reviewed, corrected (argument-free `bench-dense-anchor-crossover`, report-only panel in `bench-crossover`), re-merged master, exact-head green, squash-merged; reopened the claim with queue ownership; queued `expect=20m`; dispatched and verified the ready tag. `frontier.py workstation` now reports the repository queue replenished (this entry and bench-zero-handover-transfer).
**What's next:** the continuation fires when exact-pin evidence lands: verify the bundle digest, score `architecture/crossover.json` under the registration (full curve, every credible loss, INVALID cells, effective workers), and decide whether a minimal guarded production port is justified. Never rerun on a receipt alone.
**Caveats:** diagnostic only; physical runner state is local to the workstation and unknown from here.
**Utility:** 3 | runnable physical supply restored for a measured 17.9%/6.9% low-thread lead.
