claim: pinned-trim-cliffs-rescue
by: codex
outcome: partial
evidence: PR #1783, base b1b3326b3cec32ba265e085a315951de802dbad7, freeze 49dc89c6aa, docs/journal/2026-11-30-pinned-trim-cliffs/registration.md

**What was asked:** test the two promising pinned cells from #1282 independently of its broader schedule.
**What changed:** two default-constructor branches on the measured i9, a paired workstation recipe, an executable dispatch comparison and scorer tests. The 5T arm stays as at base.
**What I found:** with the same dispatch probe on base and candidate, exactly two of 17 simulated i9 affinity/count routes changed. Pinned 7T went from seven eager workers with 28 slots to six lazy workers with 24. Pinned 9T went from nine lazy workers with 36 slots to seven lazy workers with 28.
**Checks:** 22 plan tests and four default-entry tests passed locally, along with the dispatch probe on each revision, five scorer tests, rustfmt and Ruff. Local Rust was 1.90.0. For the plan tests the VM affinity was set to four CPUs to match its four-CPU quota. With the default five-CPU affinity the existing machine-topology assertion fails.
**What's next:** independently take the exact head of #1783 for C6 review. On green applicable checks and confirmed current performance inputs, publish its ready tag and queue `bench-pinned-trim-cliffs` with `args=--base-ref=b1b3326b3cec32ba265e085a315951de802dbad7`. Read back the physical bundle before merge. Adoption requires the frozen PASS. The wider #1282 STOP stands.
**Caveats:** the dispatch probe measures configuration. No timings or RSS measurements of this narrower candidate have been collected.
**Incidents:** none
