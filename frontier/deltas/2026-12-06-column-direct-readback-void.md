claim: column-direct-i9-transfer
by: claude-code
outcome: done
evidence: origin/evidence d36fe8a5 bundle sha256 09b17112fc98d6a633d0eb0eba17fc2a66f221024626572c7fcbb44708a1097e (100582797 B); frozen `transfer.py --readback` at 64702ceea98cc99e9d9116c3ed947e8b225f805c reproduced; `docs/journal/2026-12-03-column-direct-transfer/readback-64702cee.md`

**What was asked:** resume the read-physical continuation now that the retained bundle is on origin/evidence (#2558).
**What I found:** the attempt's exit 1 was the frozen validity rule firing inside the run. Every integrity check passes (completeness, parity, concurrency, steal, no fallback). The text A/A control is 1.104 [0.683, 1.785] over 5 pairs, against wikidata's 1.019 [1.001, 1.037], so the screen is VOID: neither a regression nor a transfer.
**What changed:** the verdict is recorded and the queue row retired. The ready tag stays as history. The claim is done and the read-physical continuation closed. Candidate cells are not computed from a VOID screen.
**Next:** no unchanged rerun. A ColumnDirect wall rescue needs a distinct, prospectively registered measurement design that addresses the text A/A noise.
**Incidents:** none
**Utility:** 2 | a three-day-old physical result is read and the stale owner blocker and queue row are retired.
