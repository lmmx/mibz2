claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: owner direction 14 December 2026 (this session, "Changelog inclusion must be selective by default"); release-plz 0.3.172 (the CI pin) run on a sandbox history in tests/test_changelog_policy.py; v0.5.25 GitHub Release 422 (CI 49246553503)

**What changed:** the product changelog is now opt-in. Before this, `release-plz.toml` grouped commits by conventional prefix and caught the rest in an `Other` group, so every swarm commit entered. That made the 0.5.25 section 147,729 characters, over GitHub's release-body limit. Removing `Other` would not have been enough: the swarm's `feat(frontier)`, `fix(frontier)`, `docs:` and experimental `perf:` commits enter by prefix.

**Now:**
- A commit appears only if its message carries a trailer: `Changelog-Performance:`, `Changelog-Feature:`, `Changelog-Fix:` or `Changelog-Compatibility:`.
- The entry is the trailer's text, with the PR link from the subject. One note on the integrating merge therefore describes an improvement however many commits built it.
- Every other commit is skipped.

The GitHub release notes, both release-plz's and the `release-notes.yml` fallback's, are the CHANGELOG section, so one policy governs both. #3309's length cap stays only as a defence.

**Checked with the real tool:** `tests/test_changelog_policy.py` runs the pinned release-plz on a sandbox with thirteen internal commit shapes plus two opted-in merges. Exactly the two notes come out. On master's previous config, all three tests fail. A new `changelog-policy` job in `test.yml` runs it.

**0.5.25 notes** replace the generated section: 172 words on OutScratchFlat, its measured gains against 0.5.24, and the packaging correction. Tags and packages are unchanged.

**Docs:** OPERATIONS's squash-message rule says when to add a trailer. RELEASING §5.4, §5c.4 and §6.1 send bundles and verdicts to the release delta instead of the CHANGELOG.
