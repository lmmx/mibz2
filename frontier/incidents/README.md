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

Other kinds: `permission-denied`, `tool-unavailable`, `merge-refused`, `merge-wrong-base`, `archive-failed`, `session-start-refused`, `stale-hold`, `corrupted-write`, `protocol-ambiguity`. Reuse a kind for a similar symptom; it is a label, not a proven cause. An unexpected refusal is a fact to record, not evidence that the permission policy is wrong: never retry a denied command or seek broader permission to work around it.

**Publishing.** Commit it with your work (it lands in your PR) or, with nothing else to land, in a PR of its own: incidents are smooth-zone files, mergeable on the lightweight checks. Verify it reached the remote. If you cannot write or push, put the short report in your final message as `incidents: unpersisted`, naming the blocker. A launcher with an independently permitted route may deposit it for you, saying it was relayed, not observed. A known unpersisted report is part of the departure handoff, never discarded.

## Review and clearing

`frontier.py brief` and `swarm.py incidents` group unreviewed reports by kind: a pressure, not an order. Review is ordinary work under the relevant claim (or a new `ops` claim if none exists). Reports are never edited or deleted (`check` enforces it); a correction is a new report naming the old one. A receipt is never deleted, but a malformed one may be amended in place, since its name must match its report. To account for one, add a separate `review-<original filename>`:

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
