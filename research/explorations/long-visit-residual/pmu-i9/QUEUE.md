# Queueing bench-long-visit-pmu-i9 (handoff; not queued by the authoring session)

The recipe is frozen at the registration commit and validated on the VM (`validate-bench-long-visit-pmu-i9`,
plus a reduced end-to-end dry run with no PMU: 306 counted runs, exactness of all 233 + 2 x 150 blocks across the
three builds, scorer reports UNMEASURED). It is **not** queued: the exploratory lane needs a workstation
queue claim on master that names the recipe, and the authoring session may push only its own research
branch, so the claim and the row must land from a queue-only change (OPERATIONS.md, "The exploratory
lane", step 2). Whoever lands them copies the two items below.

1. `frontier/claims/long-visit-pmu-i9-queue.toml` (a run card, as `island-loans-i9-queue.toml`):

```toml
id = "long-visit-pmu-i9-queue"
title = "Queue the registered i9 PMU split of the LONG visit on the 0.5.35 spelling kernel"
kind = "run"
zone = "striated"
needs = ["shell", "repo-write"]
priority = 2
status = "open"
owned_paths = ["bench/workstation-queue.txt"]
mechanisms = ["workstation-queue"]
needs_louis = ""
question = """
Can the i9 deliver one valid bench-long-visit-pmu-i9 record (research/explorations/long-visit-residual/pmu-i9, registered in PREDICTIONS.md; PR #3877)?
"""
why = """
The stale 14.1 ns LONG coefficient (3-term fit, corr 0.86, pre-P6 pin) is the largest unidentified unit in the cost map; this replaces it with contrasts on the 0.5.35 kernel and tests the control-flow account with hardware counters, fresh-page cycles accounted apart.
"""
stop_test = """
Exploratory lane only: one attempt at the pinned head behind the release rows, expect=60m, never acceptance evidence. Do not displace bench-release-preflight or bench-recalibrate-0535-retuned. No provisioning arm (those are #3884 and the output-memory claim).
"""
done_when = """
Read the exact-pin bundle, apply PREDICTIONS.md mechanically (score.py), publish the verdict (close and merge #3877, name a candidate, or reject the explanation), retire the row.
"""
```

2. The row, appended to `bench/workstation-queue.txt` behind `bench-release-preflight` (the pin is the
   pushed head of `claude/eager-pasteur-j0qzhs` that carries this directory and the Justfile import):

```
bench-long-visit-pmu-i9    claude/eager-pasteur-j0qzhs    expect=60m    pin=<40 hex>    claim=long-visit-pmu-i9-queue    lane=exploratory    registered i9 PMU split of the LONG visit on the 0.5.35 spelling kernel: per-visit mispredicts, cycles and cache levels (Wikidata x1 and distinct chunks c00, c07; default, jcc32, 0.5.34 kernels), fresh-page kernel cycles accounted apart (#3877; research only, decides nothing in production)
```

Then dispatch `exploratory-check.yml` with the recipe and the pin, hold the claim, and let the next
reconcile signal the row. Admission needs the pin to carry master's copies of the runner files
(rebase onto master first if it is stale) and a diff against the merge-base outside `src/`, `Cargo.toml`
and `Cargo.lock` (true of this branch).
