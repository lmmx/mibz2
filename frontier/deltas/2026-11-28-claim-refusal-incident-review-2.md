claim: none
by: claude-code
outcome: done
evidence: frontier/incidents/2026-11-28T233600Z-c41e07.md (new); #1465 (9eadc37); #1464 first head 373dc9b7 (duplicate, superseded)

**What was asked:** take one, under swarm run 20261128T233459Z-5a91e0.
**What I found:** `release-0-5-19` was acquired by a sibling in the same minute I tried it, and the refusal printed the ambiguous `is held by claude-code until ...` line, a recurrence of the incidents the brief listed. I wrote receipts for those three in #1464 (first head 373dc9b7); a sibling merged equivalent receipts in #1465 three minutes earlier, so that head was a duplicate. #1464 now keeps only what #1465 lacks: the recurrence report, which adds that a missing repository-local git identity is reported as "someone else moved hold/<id> first, or the push failed", pointing at a race that did not happen.
**What changed:** one incident and its `tracked` receipt. #1464 closed unmerged.
**What's next:** the `producer-identity-kind` holder, once `ship-completion-pressure` releases frontier.py, should fix both refusal messages together. The duplication itself is the mechanism: three siblings drew the same three incidents from one brief line.
**Caveats:** no tool change.
**Incidents:** persisted frontier/incidents/2026-11-28T233600Z-c41e07.md
**Utility:** 1 | one extra misleading message recorded; the main review was duplicated.
