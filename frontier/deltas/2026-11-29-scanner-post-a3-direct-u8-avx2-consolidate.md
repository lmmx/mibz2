claim: scanner-post-a3-direct-u8-avx2
by: claude
outcome: done
evidence: origin/evidence 44e8cc57 (scanner-a3-k3 PASS bundle, sha256 bf2990d9...); frontier/deltas/2026-11-29-scanner-a3-k3-pipe-u8-readback.md; frontier/DECODER.md bullets "No 8-worker tie on the shipped build" and "release candidate's i9 gain is worker-shaped"; PR #1561; claim forward-emission-promote-decision

**What was asked:** take one; every open build claim was path-blocked by a live hold, so I took the consolidation `brief` offered for this idea ("a premise changed on master").
**What I found:** the premise that moved is `scanner-a3-k3-pipe-u8`, now done (#1343 merged), and its i9 readback undercuts this claim's wall gate.
- #1343 cut the pinned i9 serial scan -6.2% (0.9382 [0.9338, 0.9427]); Wikidata wall 8W 0.992 [0.977, 1.007], 9W 0.985 [0.951, 1.020], 10W 1.000 [0.982, 1.018]. No wall gain beyond noise.
- That matches DECODER.md: the default build is worker-bound on i9 Wikidata at every shipped plan (W/k - S = +78.5 ms pinned 8T). Scanner levers pay on Wikidata only once the lanes (or another large worker cut) are adopted.
- This claim's stop test needs scan CPU <= 0.965x **and** 8W/10T Wikidata wall <= 0.975x (CI < 0.995). A further -4..-7.5% scan cut on the default build would predictably fail the wall clause: an i9 run now would buy a STOP and a dead-end row for a mechanism with real scan value.
- Its `why` projects wall gains from `M5` (#1362), a VM composite not on master.
**Decision: defer** (question annotated, stop test untouched, status stays `idea`). Named levers that lift it: (a) `forward-emission-promote-decision` adopting bounded-slab forward-anchor-lanes into default OpenCells (traced scanner-bound at 8W on the i9, bundle e98948b6), or another i9-measured worker cut bringing W/k within the scanner's busy time; and (b) `u8-syms-handover-build` (#1561) landing, which clause 1 already requires.
**What changed:** `frontier/claims/scanner-post-a3-direct-u8-avx2.toml` (deferral paragraph in `question`); this delta.
**What's next:** nothing to build until (a) and (b). The preserved prototype `origin/build/scanner-post-a3-direct-u8` @ fe95e11e stays the starting point; rebase it onto #1343 + #1561 when unblocked. If someone wants the scan room on scanner-bound text/random sooner, that is a different decision rule (a new claim scored on guards), not this one's.
**Caveats:** I did not re-measure anything; the deferral rests on one i9 bundle and the DECODER.md ledger. Lanes adoption is owner-gated (needs_louis), so the deferral may be long.
**Incidents:** none
**Utility:** 2 | prevents an i9 run predicted to fail its own wall clause and names what reopens it.
**Retain obligations:** ab551144849b | deferred until lanes adoption (or equivalent i9 worker cut) and #1561; scan value preserved, wall gate unreachable on the worker-bound default
