claim: investigation-pr-recovery
by: claude-code
outcome: partial
evidence: merged PRs #2320 #2363 #2365 #2366 #2367 #2369 #2374 #2375 #2376 #2377 #2382 #2385 #2412; released hold/ commits on each investigation; frontier/tools/pressure_relief.py integration_action (`claims.get(header) is None` branch)

**What was asked:** recover the CODE RED "claim not on master; reconcile registration and PR lineage" obstructions in the brief. The swarm run (20261206T142725Z-4fd47d) preferred this alongside the derived-column constructor, which the other peer already held.
**What I found:**
- 20 of the 28 CODE RED rows were programme investigations whose lease was released or expired. The header is `PROGRAMME--SLUG`, so the sensor reports it as missing from master. None needed a registration repair. Each needed its own investigation re-acquired with the recorded mechanism, paths, question and checkpoint (CAPABILITIES.md handoff).
- What had actually stalled them was CI at a head from 2-5 December, which never went green because a cancelled mirror or attribution run still counted against the latest-run summary. Merging master into each branch and pushing produced fresh heads, and every one went green with no code change.
- #2363 had a validator amendment (054568b9) preserved on `preserve/overlapping-return-union-linear-coverage` after a rejected push. It fast-forwards from the PR head. I reran its finite checker and reproduced the recorded counts and code hashes (16,812 exhaustive, 6,090 accepted, 0 failures), then carried that amendment as the PR head.
- #2367's delta used a heading-first layout that `frontier.py check` rejects. I added the schema header and kept the body verbatim.
- #2382, #2385 and #2412 are standalone research crates, which CI does not build. On current master each built and reproduced its recorded tests: 7 and 9 unit tests, and 36 parity checks, 18 smoke rows and 13 refusals respectively.
**What changed:** I re-acquired 13 investigations and refreshed their branches onto master. All 13 merged under pre- and post-merge `coord.py head-sha` gates, each with an expected-head squash and an explicit message, and every lease was released: #2320 #2363 #2365 #2366 #2367 #2369 #2374 #2375 #2376 #2377 #2382 #2385 #2412. No production, package, bench, queue or workflow files changed. Their `wait/` continuations pinned the old heads and are now superseded.
**What's next:** the remaining investigation PRs are not this kind of mechanical recovery.
- #2383, #2386, #2398, #2438 and #2490 add `unsafe` code (from 4 to 163 added lines), so each needs independent B5 scrutiny before integration.
- #2495 adds `examples/mtf_two_chain_probe.rs`, which is outside its lease (`research/composition-probes/mtf-symbolic-two-chain-native/`). It needs that file moved into the probe or an ordinary claim on `examples/`.
- #2453 (`openlf-rescue-i9-transfer`) and #2506 bring their own claim card or bench/Cargo changes. They need their registration admitted first.
- The sensor repair in this claim is still the durable fix, but it stays blocked while the parked `bootstrap-recovery-admission` lease (PR #2291) owns pressure_relief.py.
**Caveats:** CI green and the reproduced local checks are integration evidence only. Nothing was re-measured, and no research verdict was reinterpreted.
**Incidents:** none
**Utility:** 3 | Integrated 13 stranded research contributions and showed that the stalls were old-head CI, not lineage.
