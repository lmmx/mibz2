claim: opt-in-heavy-ci
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-23-opt-in-heavy-ci/; tests/test_ci_gate.py; .github/ci_gate.py

**What was asked:** heavy CI on request, without weakening any check (owner, 23 December 2026).

**What I found:** on 23 December pull requests used 8,739 runner minutes, 6,604 of them on heavy jobs at 94 heads that were never merged. `coord.py checks` passed a head whose heavy jobs had not run, because it judged only what it found there; with checks on request that would have passed any unlabelled head.

**What changed:** a push runs frontier, attribution and pre-commit. The `ready` label (`coord.py ready`) requests the rest for that head. `coord.py checks` now runs master's `.github/ci_gate.py`, which lists every check in `.github/ci_checks.json` as validated, omitted, pending, never run or failed, and passes only the first two. `ci_scope.py` decides relevance, unmodified, so #3933 slots in. Tests assert that the table equals the workflows, and that each guard is needed.

**Also repaired:** cells-gap.yml had last run on 24 November and failed on master since `just submit` began passing an absolute path. Its test now compares the file, not the spelling.

**Waivers it replaces:** queue-only pull requests, content that CI had already passed, jobs argued to be out of reach, and macOS jobs without a runner. Each now needs its own pass, or the classifier's omission.

**What's next:** `frontier/OPERATIONS.md` is held by research-ci-scope; its merge-gate section is folded once that hold ends, before this merges. Independent review at the exact head. After landing: relabel pull requests in flight, check one research-only head live, and add the "after" latency to the notebook.

**Caveats:**
- Editing ab-recipe-validation.yml changes every recipe's key once, so each is validated again once.
- CI.yml and miri.yml count as release inputs: land this before a release candidate is pinned, not after.
- A head pinned for the workstation needs its label first, since the signal gate reads check-commit and ab-recipe-validation there.
- The pull request's own runs use its own copies of the workflows. Review of `.github/` changes stays the safeguard; the gate lists them.

**Incidents:** none
