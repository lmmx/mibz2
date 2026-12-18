claim: release-0-5-29
by: claude-code
outcome: partial
evidence: base v0.5.28 233673b9a921fdf589c1304f24b2674f936a2fc5; registration base master 88b056309; #3399 bb1324b83 (B5 review #3421, ADOPT 2026-12-15-u8-handover-i9-adopt.md); #3405 1bf62b23

**What was asked:** expedite 0.5.29 qualification and publication, folding ready candidates into one qualification (owner instruction relayed 15 December 2026).
**What I found:** two accepted default-path changes sit on master after v0.5.28: #3399 (frozen i9 ADOPT, B5-reviewed) and #3405 (Python decompress, -20.1% wall at 4 threads). No holder had 0.5.29.
**What changed:** registers `release-0-5-29` at P1 with its gate map; no pin is dispatched yet.
**What's next:** hold the claim, decide §5c (worker counts at the u8 handover head), merge #3433 so the release scaling queues through the ref gate, fold any candidate merged before the preflight is dispatched, then queue `bench-release-preflight` at the final pin and dispatch Deploy Release on a valid pass.
**Caveats:** the candidate list may grow before dispatch; a pin change is superseded explicitly, never silently.
**Incidents:** none
