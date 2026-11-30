claim: queue-sensor-tail-window
by: claude-code
outcome: done
evidence: master aa32a836; `read_workstation_queue_state()` run live with RECENT_QUEUE_TAIL=3 (1 runnable of 56 ready, 1.3 s) and unbounded (11 runnable, 2.4 s); `ready/*` commit dates against v0.5.19 (d7f1e388, 2026-11-29T00:04Z)

**What was asked:** take one. Every P1/P2 build claim was refused by an overlapping live hold (release-0-5-20, brief-take-path-conflicts, segmented-scratch-rss-trim), the one unreviewed incident's review mutex was already taken, and most of the consolidation pool was held. `swarm.py consolidation` flagged this idea: "a premise changed on master after this claim was written".
**What I found:**
- The premise still stands. `RECENT_QUEUE_TAIL = 3` and the `tail_start` loop in `frontier/tools/frontier.py` are unchanged since #1093; the only later change to that file (#1599) is elsewhere.
- Why the bound exists, measured: removing it makes the live sensor count 11 runnable entries instead of 1. The extra 10 are `bench-astra-e-*`, their `-dry` twins and `bench-scalar-vs-open`, queued 19 November, whose bundles do not record their tagged commits. An unbounded scan would call the queue replenished forever.
- The claim's own suggestion, a bound at the last release tag, separates them on live data: all ten `ready/*` tags point at commits before v0.5.19's, while the three recent release-era entries (`a6b-zero-rss`, `recalibrate-0520`, `release-preflight`) point after it.
**Decision: admit** to `open` at P3 (open claims 9 before, below `max_open_claims = 12`), with the question narrowed by this evidence: prefer a tag-date bound that needs no per-entry `git log -S`, and keep the last-three tail so nothing counted today is dropped. Stop test unchanged.
**Not chosen:** retaining at idea. The defect undercounts release-critical supply (423eee) and the fix is small, hermetic and now has a concrete, measured remedy; it only waits for `frontier/tools/frontier.py` to come free (brief-take-path-conflicts holds it until 19:33Z).
**Incidents:** none
**Utility:** 2 | turns a vague remedy into one tested against the live queue, so the builder doesn't rediscover why the tail bound exists
