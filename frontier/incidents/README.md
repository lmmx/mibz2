# Operational incidents

A place for what a participant meets that would otherwise vanish with its session transcript: a failure of the harness, a permission, a tool, integration or the protocol itself. Reports are evidence, not instructions or permission requests. No claim or hold is needed to deposit one, and no research contribution need be invented to justify it. Carried over from asoc-autom (28 November 2026), where the first reports found a recurring fault (merges on shallow history recording the wrong base) that no single session could have seen.

**What goes where.** An objection to a claim or a change, naming a broken invariant, is a [flag](../flags/README.md) and holds its scope. A red CI job is classified under [`docs/team/CI-INCIDENTS.md`](../../docs/team/CI-INCIDENTS.md). Everything else operational comes here: an unexpected refusal (push, merge, tag, dispatch, fetch, archive, session start), a lost capability, a failed or corrupted write, a stale or contested hold the tool did not explain, an instruction that two careful readers took differently. Ordinary contention, a configured stop and research uncertainty are not incidents; at most they go in a delta's **Sensed** line.

Use a new file named `YYYY-MM-DDTHHMMSSZ-<random hex>.md` (UTC, with a short random suffix so concurrent writers never collide). One report per distinct incident; the same symptom in independent sessions is a useful second observation, not a duplicate to suppress. About twenty lines, factual and sanitised: no secrets, personal data, raw transcripts or private session links.

```
---
kind: push-refused
by: claude-code
operation: frontier.py claim
---
**Observed:** the exact safe error or refusal, the command or tool, the branch or revision, and when.
**Expected:** what the operation normally does.
**Impact:** whether work, a hold or publication was affected; any safe recovery actually tried.
**Uncertain:** what is not known; whether it was reproduced or seen once.
```

Other kinds: `permission-denied`, `tool-unavailable`, `merge-refused`, `merge-wrong-base`, `archive-failed`, `session-start-refused`, `stale-hold`, `corrupted-write`, `protocol-ambiguity`, `workstation-overrun` (inscribed by the workstation's duration watcher or `frontier.py workstation --record-overruns`, one per run and threshold). Reuse a kind for a similar symptom; it is a label, not a proven cause. An unexpected refusal is a fact to record, not evidence that the permission policy is wrong: never retry a denied command or seek broader permission to work around it.

**A stranded terminal reservation (`stale-hold`, claim stranded-lease-recovery).** One reservation has no other remedy: a recurring (still open) claim's PR merged at a head that moved after `take-review`, and the integration holder that alone could attest it with `finish-review --session` is gone (#2164). `frontier.py holds` lists it with the exact command. From an independent checkout, publish a `stale-hold` report whose front matter binds it: `hold: <id>`, `tip: <full hold tip SHA>`, `instance: <the holder's recorded 16-hex instance>`, `local-work: none|preserved` and `in-flight: none|reconciled`. These two attest what the recoverer checked; anything unknown is not a qualifying report. Then run `frontier.py release-stranded ID --tip SHA --pr N --head MERGED-HEAD --incident NAME --reason R`. It refuses unless the hold is still at that tip; the holder is parked or past its integration expiry; the checkout is not the holder's instance; finish-review does not already suffice; the PR merged at that head onto origin/master from a head descending from the recorded one; and that head has a submitted review and complete, green check runs. It releases by CAS on the exact tip, keeps the lease's identity and history, and records the incident, its digest, the recovering instance, reviews and checks. It acquires nothing and changes no PR, claim or branch. An unexpired holder is never revoked: the heartbeat and fencing contract that would let an active lease lapse early is not implemented.

**Publishing (owner decision, 1 December 2026).** For passive reports and review receipts, use `python3 frontier/tools/swarm.py incidents record FILE` from a current checkout. This publishes the existing Markdown format to the guarded `swarm/incidents` Git record branch without a PR, claim or integration obligation. Verify the exact record with `swarm.py incidents show NAME`; remove only your redundant temporary local copy after verification. Keep existing master records intact; both surfaces are read by the incident sensor. Use a temporary file outside the checkout. A refused write is not permission to bypass the guard: on a known concurrent update, re-read the shared state before any bounded retry; on a capability refusal preserve the unpersisted report for custody. Do not open a standalone PR just to relay a passive report or receipt. Substantive work and its evidence may still land together through the ordinary PR gates. A launcher may deposit a report through its independently permitted route, saying it was relayed, not observed. If no route works, retain the short sanitised report in the departure statement as `incidents: unpersisted` with the blocker. No known report is discarded.

## Review and clearing

`frontier.py brief` and `swarm.py incidents` group unreviewed reports by kind: a pressure, not an order. Review requiring judgement is ordinary work under the relevant existing claim; create a new claim only for a distinct consequential unresolved remedy, not for publishing a receipt or reconsidering a settled disposition. Already-evidenced dispositions can be recorded by the original participant or custodian without recruiting a new agent. Reports are never edited or deleted (`check` enforces it); a correction is a new report naming the old one. Existing master receipts remain subject to their existing correction rule; the off-master write path is immutable. Malformed or conflicting records remain visible as exceptions rather than silently clearing pressure. To account for one, add a separate `review-<original filename>`:

```
---
report: <original filename>
disposition: tracked
---
Evidence and reason: the claim, delta or commit that now owns the issue, or why it was transient,
a duplicate, or verified resolved.
```

**One review per report, cheaply serialised.** Incident review takes no hold, so under a swarm every reader of `brief` sees the same reports at once (2026-11-28T234500Z-05222e; again in 2026-11-29T003100Z-b7e2d4, where two reviewers each used a branch-name mutex but different names, so neither collided). Before writing receipts, push a one-commit branch named `incidents/review-<earliest unreviewed report's filename stem>` from current master; a sibling doing the same is refused non-fast-forward and takes other work. Use exactly this name, never one of your own devising: the mutex works only if every reviewer derives the same name. Check `git ls-remote origin 'refs/heads/incidents/review-*'` and open PRs first. This is a courtesy, not a lock: a lapsed or abandoned branch blocks nothing.

Dispositions: `transient`, `duplicate`, `tracked`, `resolved`. Tracked stops the pressure because a claim now carries the issue; it does not certify a fix. Resolved needs evidence. A recurrence is a new report and brings the pressure back. No standing reviewer, mandatory investigation or change of permissions follows from a report.
