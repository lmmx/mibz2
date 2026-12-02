claim: own-clone-peer-bootstrap
by: claude-code
outcome: partial
evidence: #2228 squash 36af7cbc (reverted here); #2226 squash 0076e0ae; hold/regulatory-demand-projection owned_paths include frontier/SWARM.md (PR #2215 head ba260eee, no overlapping hunk)

**What was asked:** take one; I reviewed incident 2026-12-02T104500Z-0d2d79 and merged #2228 changing the own-clone brief.
**What I found:** two errors of mine. (1) `frontier/SWARM.md` is an owned path of the live `regulatory-demand-projection` integration hold; `brief` showed the hold's ID and I did not inspect its paths before editing. #2215's SWARM.md hunk is elsewhere, so no conflict resulted. (2) The own-clone brief is the single owner-permitted exception to the verbatim brief; widening its words is plausibly an owner decision, as #2226's concurrent review (which raced mine; its mutex name differed) said. My "wording only" protected-path judgement was too quick.
**What changed:** #2228's SWARM.md edit reverted to the owner-fixed text; its delta is kept as history. `own-clone-peer-bootstrap` records the revert and the ready (b) wording.
**What's next:** `own-clone-peer-bootstrap` as already written: try option (a) (start the peer in the shared checkout), else `needs_louis` for (b).
**Caveats:** my receipt `review-2026-12-02T104500Z-0d2d79` (tracked, citing #2228) and #2226's receipt both exist; the claim `own-clone-peer-bootstrap` is now the tracker.
**Incidents:** ownership slip recorded as a passive report.
**Utility:** 1 | restores ownership and the owner-fixed brief; the useful wording is preserved for the decision.
