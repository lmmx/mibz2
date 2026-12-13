claim: none
by: claude-code
outcome: done
evidence: 45 swarm/incidents receipts review-<report> for every report unreviewed at master 9ddd61d8 (2026-12-08T202617Z-db371c through 2026-12-13T121000Z-fc222c); continuation decoder-composition--count-candidate-route--merge-pr-2899 recorded done; three new idea cards

**What was asked:** `take one within regulation` (regulatory swarm 20261213T155654Z-1a9cb8). Every P1 regulatory card was either under a live hold or deferred until a named new lever. The swarm's largest takeable regulatory pressure was the 45 incident reports left unreviewed since 8 December. I took the serialised review mutex, `incidents/review-2026-12-08T202617Z-db371c`.
**Dispositions:** 18 transient, 16 resolved, 9 tracked, 2 duplicate. Each receipt gives its evidence. The common patterns are:
- Generic remote `(failed)` push rejections (10 reports, 9 to 10 Dec). Every one was recovered by a fresh read and an ordinary retry or route, with no loss. The tools reported each as an uncertain non-CAS failure, as continuation-cas-push-diagnostics intended.
- A fresh checkout missing repository-local Git identity or rustup (6 reports). This is a known setup step, resolved within each session.
- Usage or quota stops. Codex resumed within its deadline. Four Antigravity preference swarms on 12 December did not. Their 50 own clones hold unpushed prototypes, all their holds expired, and `depart --repo` fails on every clone.
**Untracked live defects, registered at idea:**
- `merged-review-card-closure` (db371c). A `review` card whose PR merged has no route to done: `claim --consolidate` refuses review. This affects three live cards: pulse-local-custody-barrier, take-review-post-merge-owner-step and workstation-duration-pressure.
- `continuation-watch-disposition-fence` (5eed7f). A watcher's late observation overwrites a live acquisition or a done disposition. continuation.py is unchanged since #2526, and the reporter's offline reproduction is its frozen stop test.
- `quota-stopped-clone-salvage` (fef7c5, b6e122, e16abd, fc222c). This needs the owner's salvage-or-decline decision (`needs_louis`), and only the devbox that holds the clones can act on it.
**Done directly:** the continuation for merged PR #2899 had been left acquired when origin refused its done push on 9 December (289901). I verified the merge at the pinned head (48a85280, squashed as 3af18b7d) and recorded done. Relay incident 148e2d was observed at 01:59Z. The owed-cursor guard (d269f9ab) landed at 02:08Z the same morning.
**Flag:** take-review's refusal of a live consolidation says "its holder integrates it". The working route (a71c6e, a71d9c; #2964 and #2987 merged) is to release and let an independent integrator take-review, because verify exempts only an integration-phase lease. One wording fix in that message would prevent a third report.
**Utility:** 2 | the brief's incident pressure is gone, three latent defects now have frozen tests, and one stranded continuation is closed.
