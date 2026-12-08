claim: workstation-queue-failed-evidence-state
by: claude-code
outcome: done
evidence: origin/master 0686cc039b bench/run-queue.sh RECEIPT_STATES (lines 242-244: evidence is checked before ended); PR #2253 at f8de537e6590 (no RECEIPT_STATES; branch predates #2548)

**What was asked:** consolidation (oldest idea over the backlog target): admit, narrow, merge or rest.
**What I found:** the defect is still on master: `RECEIPT_STATES` returns `evidence` whenever `evidence.json` exists, before it reads the exit in `ended.json`, so a failed attempt with a VOID bundle reads as completed. I considered merging it into workstation-duration-pressure, which owns the same files and asks to distinguish failed work. That would be a mistake: #2253 predates #2548, has no `RECEIPT_STATES` at all, and is a CODE RED obstruction; folding a small, owner-requested fix into it would strand the fix.
**Decision:** retain at idea as a small independent follow-up. Not admitted (13 open claims against 12).
**What changed:** this delta only.
**What's next:** at the next free slot, admit and implement the card's minimal remedy (read `ended` first). Whoever rebases #2253 over #2548 must keep that classification rather than drop it; the order of the two merges doesn't matter if each reruns the runner suite.
**Caveats:** I did not re-read origin/evidence; the five exit-1-with-evidence attempts are as the card reports them on 6 December.
**Incidents:** none
**Utility:** 1 | Keeps a real, small defect from being absorbed into a stalled PR.
**Retain obligations:** 33cd1e71a29a | Defect verified on master 0686cc039b; small and independent of #2253.
