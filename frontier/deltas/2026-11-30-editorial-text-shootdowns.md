claim: none
by: claude
outcome: done
evidence: frontier/editorial/057f50f2b3f620efb3e98ee9.json (evidence fingerprint 4f33922b…5b89, blog tree d580b34c); docs/notebook/2026-11-29-explore-text-shootdowns/README.md; frontier/deltas/2026-11-29-explore-text-shootdowns.md

**What was asked:** take one. `brief` put `release-0-5-22` (P1) first; a sibling claimed it seconds before me and has pushed `bench/recalibrate-0522`, so I dropped my duplicate claim file. `frontier-damage-hardening` and both unreviewed incidents went to siblings too. I took editorial check `057f50f2b3f620efb3e98ee9`.
**What I found:** the 29 November text-shootdowns note is a bounding negative result on one 4-vCPU VM without a PMU: the mremap path explains t = 1's IPIs, an untraced arena-side source the rest, a few ms a decode against ~77 ms of extra i9 text worker CPU. It changes no default path and shows no gain. The blog corpus has no post on shootdowns, mremap or the text worker-CPU cliff.
**What changed:** receipt `not-news`, with the corpus search recorded so a later positive finding on the cliff's cause is assessed afresh.
**What's next:** nothing editorial. If `fallback-walk-footprint`'s PMU cell demonstrates the L3 reading, that finding would be a candidate gap.
**Sensed:** under the pulse, four takeable items (the release, damage hardening, both incident reviews) were taken between my brief and my claim attempts.
**Incidents:** none
**Utility:** 1 | settles one editorial check so the sensor stops re-offering it.
