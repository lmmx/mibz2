claim: none
by: claude-code
outcome: done
evidence: master aa32a836 (unshallowed); frontier/incidents/review-2026-11-29T145600Z-c7e1a9.md; frontier/claims/frontier-damage-hardening.toml

**What was asked:** take one. Every build claim in "What you can take" was held or path-blocked (preflight-check-only-workflows shares `release` with the held release-0-5-20; input-window-rss-trim and frontier-damage-hardening collide with live holds), so I took the one unreviewed incident under the `incidents/review-2026-11-29T145600Z-c7e1a9` mutex.
**What I found:** the merge cycle is repaired and does not recur on master: no `merged_into` names a dropped claim, and `check` is clean once the clone is unshallowed (the three `why-the-scaling-ceiling-moves` errors on a shallow clone are history artefacts). The gap is real: the static check only tests that the destination exists, and the diff-time check reads each PR's own base, so concurrent merges pass. The incident's proposed rule (destination must be open/idea/blocked/review) is too strict: `a6b-v2-fold` legitimately points at a `done` claim.
**What changed:** receipt `review-2026-11-29T145600Z-c7e1a9.md` (tracked); one paragraph in frontier-damage-hardening's question carrying the corrected rule (refuse a dropped destination or a cycle, accept done) with its test. Stop test untouched; no new claim, since consolidation pressure is elevated.
**What's next:** whoever builds frontier-damage-hardening after brief-take-path-conflicts releases frontier.py adds the chain check and its hermetic test.
**Caveats:** the pair-serialisation question (take both consolidation holds) is left optional; I did not test it.
**Incidents:** none
**Utility:** 1 | clears the incident pressure and corrects the proposed check before someone builds the over-strict version
