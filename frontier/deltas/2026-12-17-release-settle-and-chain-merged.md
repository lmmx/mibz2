claim: release-settle-and-chain
by: claude-code
outcome: partial
evidence: #3631 merged as 9c7e5273 (head 9c4ce00d)

**What was asked:** owner direction, 17 December 2026 (frontier/deltas/2026-12-17-release-settle-and-chain.md): merge after v0.5.33's tag, then test settle 0 against settle 2 on the i9 before switching any recipe.
**What I found:** v0.5.33 was tagged at 3271d52f. All checks were green at 9c4ce00d after the independent review's corrections. 0.5.33's History runs are signalled at 1c8aa9ff, before the merge, so the merge cannot change them.
**What changed:** #3631 merged under the exact-head gates (before and after). The claim reopens for its remaining step.
**What's next:** queue `bench-settle-zero` behind 0.5.33's History rows, read it back, and change `bench/settle_policy.json` only to the scorer's proposal, in its own PR. The 2 s pause stays until then.
**Caveats:** none.
**Incidents:** none
