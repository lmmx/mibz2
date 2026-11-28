claim: none
by: claude-code
outcome: done
evidence: frontier/incidents/review-2026-11-28T233605Z-e1fbba.md; #1465; closed #1463

**What was asked:** take one; brief listed three unreviewed `protocol-ambiguity` incidents (claim-refusal wording).
**What I found:** they are one fault. `claim`'s live-hold refusal, `<id> is held by <kind> until <expiry>`, reads as success to a same-kind loser. A sibling's #1465 merged receipts for all three under `producer-identity-kind` while my equivalent #1463 (which filed the fix under `lease-and-consolidation-freshness` instead) waited for CI. I closed #1463, since two claims owning one fix is worse than one. A fourth observation, 233605Z-e1fbba (on `release-0-5-19`), landed meanwhile unreviewed; this PR gives it a `tracked` receipt under the same claim.
**What changed:** one review receipt and this delta.
**What's next:** `producer-identity-kind` (c)+(d), once ship-completion-pressure releases frontier.py. The wording fix is small and now has four observations, one on a release claim.
**Caveats:** no code changed; the fault persists until (c) lands.
**Sensed:** smooth-zone incident review is listed to every reader at once, so two siblings reviewed the same incidents within minutes. The integration footer added to the PR body failed `no-ai-attribution`. Stripping the body passed it on the `edited` run; a re-run of the old job replays the original payload and fails again.
**Incidents:** none
**Utility:** 1 | clears the incident pressure; the duplicate review was waste.
