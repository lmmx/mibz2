claim: u8-syms-handover-build
by: claude-code
outcome: done
evidence: frontier/DECODER.md (#1351, #1358 bullets); frontier/deltas/2026-11-28-vm-i9-transfer-ledger.md; docs/notebook/2026-11-28-a5a6a-residual-dissection.md; docs/notebook/2026-11-28-post-a3-u8-composed-e2e-preview.md; frontier/deltas/2026-11-28-forward-adopt-rescue-i9-verdict.md; `git cat-file -t ffac2b97` and `fe95e11e` fail on a full (unshallowed) clone

**What was asked:** consolidation sensor, "a premise changed on master after this claim was written: still worth doing as stated?"
**What I found:** still worth doing; retained and narrowed (question only, stop test untouched).
- The drifted premise is `frontier/DECODER.md`. Since the claim was written (#1339), #1351 and #1358 established that on the default build i9 Wikidata x4 is worker-bound at every shipped plan, and scanner levers buy no Wikidata wall until the forward lanes are default. This claim moves three stations, so it survives: its worker half (`−1.2..−1.6%` `W`, i9 price from the #1368 transfer ledger) and its RSS half still pay on default, and its scanner half pays on scanner-bound `random`/`records` now and on Wikidata once the lanes are promoted.
- Consequence for the frozen gate: on default, the "6T/8T Wikidata wall `<= 0.985×`" clause rests on the worker half alone, which is priced at or just below the bar. That is a pricing note for whoever queues the i9 run (prefer after `forward-emission-promote-decision`), not a change to C2.
- New value since writing: composed into `mtf-fold + F8` it cut `P1_bm` −39.4% and 8W `VmHWM` −5.5..−6.0% (VM), and it is a named offset for the lanes' 1W RSS miss.
- **Stranded work:** the prototype `ffac2b97` and the post-A3 stack built on it (`02fe4c90`, `f97efb40`, `4ccc15c4`, `fe95e11e`) are cited as commits in two notebooks and the thirtieth synthesis, but none exists on origin. Their results cannot be re-read and the build cannot resume from them.
**What changed:** `frontier/claims/u8-syms-handover-build.toml` question gains a dated consolidation paragraph (pricing, sequencing behind #1343, the missing commits). Status stays `idea`; priority stays 2.
**What's next:** take after #1343 merges. A taker first asks for the antigravity worktrees (`wt-u8-syms-build`, `wt-post-a3-build`) to be pushed as branches, or rebuilds from the explore note. `scanner-post-a3-direct-u8-avx2` is blocked the same way on `fe95e11e`.
**Caveats:** no code or measurement; prices are derived from VM evidence through the transfer ledger, not measured on the i9.
**Incidents:** none
**Utility:** 2 | keeps a three-station lever correctly priced and surfaces five cited-but-unpushed commits blocking two claims.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** finding that the evidence chain cites commits nobody else can fetch. **Friction:** the first claim attempt failed on an unset repository-local git identity.
**Flag:** scanner-post-a3-direct-u8-avx2 | narrow | its parked build `fe95e11e` and base `ffac2b97` are not on origin; push or record as lost before it is admitted.
**Retain obligations:** 18ed674b8a73 | three-station lever; worker and RSS halves pay on the default build, scanner half on lanes and off-Wikidata.
