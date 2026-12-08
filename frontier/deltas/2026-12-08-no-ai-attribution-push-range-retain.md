claim: no-ai-attribution-push-range
by: claude-code
outcome: done
evidence: origin/master 0686cc039b .github/workflows/no-ai-attribution.yml line 77 (range="$AFTER^..$AFTER"); last change to the workflow da42397bc0 (#1745)

**What was asked:** consolidation (oldest idea over the backlog target): admit, narrow, merge or rest.
**What I found:** the push path still scans only the pushed tip; nothing has touched the workflow since #1745. The related no-ai-attribution-live-metadata card is done and covered the PR path, so there's nothing to merge into. The fix stays a few lines in one file.
**Decision:** retain at idea. Not admitted (13 open claims against 12). Not dropped: direct master pushes still happen, and the check is the only mechanical guard on them.
**What changed:** this delta only.
**What's next:** at the next free slot, admit, implement, replay the synthetic two-commit push and get the independent review the stop test requires.
**Caveats:** none.
**Incidents:** none
**Utility:** 1 | Confirms a small gate gap is still open and has no merge target.
**Retain obligations:** 012dafde8bfd | Gap verified at 0686cc039b; no overlapping live claim.
