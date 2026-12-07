claim: none
by: claude-code
outcome: done
evidence: frontier/ledger.tsv row 1775; PR #1775 (d025effb6e); origin/evidence 22f2d7d6; dead-ends.tsv a6b-endpoint-build; PRs #2386 #2398 #2438 #2490 #2576 #2007 #1940

**What was asked:** audit the 11 `experimental` ledger rows and the decoder PRs blocked on lineage; move each change with valid physical evidence to default or to an exact handoff.
**What I found:** one mechanism qualifies and had already shipped unrecorded. The four-lane forward walk (#1110, #1217, #1312) became the default OpenCells walk in #1775 (owner Option 1, i9 bundle 22f2d7d6, in v0.5.23), but #1775 had no ledger row, so the three rows still read as opt-in only. Every other row lacks promotion evidence by design or by verdict:
- #895, #1943 (ideal-parts oracles, construction replay): research instruments, never a default path. Terminal as `experimental`.
- #1268: Cargo.toml comments only; nothing to promote.
- #1010, #1041, #1132, #1234 (mtf-fold, scan oracle): VM-only, batch measure STOPped on guards. Successor `mtf-fold-streaming-admission` (blocked). Its recorded reopen condition is now met: #1940 is closed unmerged and `hold/low-thread-open-unification` is released (expired 2026-12-02T22:55Z). It reopens through ordinary consolidation when an admission slot opens (cap currently 12/12).
- #1053 (a6b endpoint redesign): valid i9 run, frozen STOP/KILL (dead-ends.tsv `a6b-endpoint-build`). Not promotable. Live successor: `a6b-overlay-dict-route-scoped-rescue`, PR #2592 at 71241b0b, hold live, waiting on admission; do not duplicate.
Lineage-blocked decoder PRs: none carries physical evidence for a production change. All five are branch-only research probes, each under a live lease: #2386 (`fused-adaptive-open-stack`, to 06:15Z), #2398 (`direct-mtf-rolling-slab-open` plus the `rolling-slab-capacity-repair` hold and open flag), #2438 (`direct-mtf-fwd-dense-anchor-pool`, to 01:14Z), #2490 (`avx2-rle2-collapsed-huff-mtf-open`, to 01:10Z), #2576 (`wavefront-factored-column-constructor`, to 23:21Z; ready pin `bench-wavefront-column`, no evidence returned yet). Their exact handoffs are their holders; the lineage obstruction (investigation lease, no claim file on master) is a tooling question for whoever holds them, not a promotion route.
**What changed:** `frontier/ledger.tsv` gains the #1775 `default` row with its i9 figures and the accepted RSS miss; historical rows unchanged.
**What's next:** when a slot opens, reopen `mtf-fold-streaming-admission`. Read #2576's i9 evidence when it returns. #2007 is stale: it would add a second #1943 row that master already has. Whoever holds it should close or rebase it without the duplicate.
**Caveats:** the ledger lacks rows for other default PRs between v0.5.19 and v0.5.23 (`--missing` checks only since the newest tag). I backfilled only the promotion this audit needed.
**Incidents:** none
**Utility:** 2 | the ledger and `news` now show the forward walk as shipped default, and every experimental row has a recorded disposition or successor.
