claim: release-tag-shallow-clone
by: codex
outcome: done
evidence: build/release-tag-shallow-clone at 39b6d15f; master f23a1059; tests/test_frontier.py

**What was asked:** Restore release recognition when a shallow checkout cannot reach the previous version tag.
**What I found:** On master, a depth-two clone with four software commits since v0.0.1 omitted the due release. With the fix, the same fixture reports all four commits.
**What changed:** Applied the prepared branch's lookup and regression test to current master. The release and ready-tag readers share one lookup, which fetches missing tags and history once and returns unknown if the fetch fails.
**What's next:** The next frontier check in an affected clone can discover the due release without a manual fetch.
**Caveats:** The first lookup with a missing tag needs access to origin.
**Incidents:** none
