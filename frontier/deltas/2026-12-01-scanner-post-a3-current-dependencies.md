claim: scanner-post-a3-direct-u8-avx2
by: codex
outcome: done
evidence: cc2dfab6; preserved branches ffac2b97 / 02fe4c90 / f97efb40 / 4ccc15c4 / fe95e11e; origin/evidence 395151e930 (sha256 2205be53c6896081f97118a5b26848c2128c1c27dc63d5e361443703dddd4509); frontier/deltas/2026-12-01-scanner-post-a3-primary-readback.md

**What was asked:** Take one; consolidate the scanner follow-up against the current released decoder after eligible reviews and other contributions were held or refused.
**What I found:** Lanes ship in v0.5.23, but the scanner/worker handover still uses Vec<u16>. Both prototype branches and their intermediate commits are preserved. The saved harness runs pinned 8T/10T default plans: the digest-verified release-scaling bundle observes six/seven workers in 10/10 rounds, not forced eight/ten workers. Its one-copy, centisecond CPU rows establish identity, not the x4 bottleneck or a new gain.
**What changed:** Narrowed the question and retained idea status. Recorded the exact existing dependency, preserved source, the two bench paths needing ownership, the absent required registration and stale harness baseline, and G1's changed set_len initialization proof despite its safe decode body. Frozen stop test and historical verdicts are unchanged.
**What's next:** Existing u8-syms-handover-build is the representation prerequisite. After it lands, port the preserved scanner delta with appropriate path ownership, re-pin and review the recipe, and price its actual plans using the existing model-renewal/station evidence. No duplicate build or new gate.
**Caveats:** No new benchmark, re-port, safety verdict or station-balance claim. B5 applies to changed unsafe/memory-safety arguments even in G1; historical Miri results do not validate a future port.
**Sensed:** Earlier take-review attempts hit already-recorded head-card/base ancestry obstructions; competing consolidations and one admission-epoch race were refused atomically. Fresh origin confirmed no leaked hold after the race.
**Incidents:** persisted frontier/incidents/2026-12-01T182145Z-2e2019.md (gh pr edit's retired Projects-classic query; REST used for the final body)
**Utility:** 2 | Makes the preserved implementation reusable without duplicating compact handover or mistaking pinned thread requests for worker counts when pricing its frozen wall gate.
**Retain obligations:** 2f638a5c29ce | Lanes now ship, but the frozen compact-handover prerequisite is unmet; retain this distinct follow-up with actual recipe plans and preserved-source preparation explicit.
**Handoff:** PR #2019 awaits exact-head mechanical checks and independent take-review integration. The current client refuses verify for an idea-status consolidation producer; the card-plus-records diff supports its existing integration path after release.
