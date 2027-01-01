claim: planner-0542-calibration
by: chatgpt
outcome: done
evidence: 84fd85777 (freeze), 766c34591ba710efcf0b0843d853ba3711b5320b (recipe), f4c931b02 (planner and handoff), research/cost-map/demand/README.md, research/cost-map/demand/repeat.json

**What was asked:** Audit the 17 prices against published v0.5.42 and leave the actual planner, exporter and an off-i9-tested diagnostic ready for review without interfering with #4233.
**What I found:** All 17 lapse. The current account reproduces the eight original errors, −9.02% bias and 20.59% worst. An untimed census found 9,899,663 large fallback rows on c02 versus none on x1, x4 or c05. On whole c02, −15.57 [−15.72, −14.85] ms could reflect more CPU work, less concurrency or both.
**What changed:** Pinned the CLI and exporter to matching stage evidence, split user and kernel sensitivities, retired stale knobs and cross-referenced counts. Added a checked compressed input path, conditional floors, frozen forecasts, independent readback and controlled Open versus lazy measurements. No decoder, queue or ready tag change.
**Checks:** 42 planner, 23 recalibration and 14 exporter checks passed. The portable schema passes. The clean dry recipe checked six route/input hashes and eight matched kernel cases. Simulated phase deltas repeated exactly. Only the direct-placement counts varied in the second census.
**60-minute reassessment:** Stop at the hardware boundary. Whole c02's residual is equivalent to 150.02 [143.10, 151.46] more CPU ms at fixed occupancy, or 7.65 [7.64, 7.73] effective processors at fixed CPU demand. These conditional ranges carry only the observed wall uncertainty. More VM modelling cannot select between them.
**What's next:** Review 766c34591 against demand/RULE.md and the exact handoff in demand/README.md. Defer any workstation request until #4233 is clear. The strongest missing test is whole c02/c05 fallback and front cycles beside the two independent pressure sweeps. Preserve new scores and any voids separately.
**Caveats:** No physical study, new calibrated price, qualified improvement or new holdout score. The 0.5.24 ideal-parts oracle and 0.5.33 floor estimates remain historical. The VM's dispatch override and simulated caches are diagnostics.
**Incidents:** none
