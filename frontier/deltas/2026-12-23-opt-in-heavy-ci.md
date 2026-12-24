claim: opt-in-heavy-ci
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-23-opt-in-heavy-ci/; tests/test_ci_gate.py; .github/ci_gate.py

**What was asked:** heavy CI on request, without weakening any check (owner, 23 December 2026).

**What I found:** on 23 December pull requests used 8,739 runner minutes, 6,604 of them on heavy jobs at 94 heads that were never merged. `coord.py checks` passed a head whose heavy jobs had not run, because it judged only what it found there; with checks on request that would have passed any unlabelled head.

**What changed:** a push runs frontier, attribution and pre-commit. The `ready` label (`coord.py ready`) requests the rest for that head. `coord.py checks` now runs master's `.github/ci_gate.py`, which lists every check in `.github/ci_checks.json` as validated, omitted, pending, never run or failed, and passes only the first two. `ci_scope.py` decides relevance, unmodified, so #3933 slots in. Tests assert that the table equals the workflows, and that each guard is needed.

**Also repaired:** the site preview, whose action ignores `labeled` and so deployed nothing. And cells-gap.yml had last run on 24 November and failed on master since `just submit` began passing an absolute path. Its test now compares the file, not the spelling.

**Exceptions kept** (owner, 24 December 2026): a macOS job that no project step of ran, a queue-only diff, and a blog-only diff's `look` and preview. The gate shows each as `excepted`, never validated. A failure at the head stands until that job passes, whatever was re-run or unlabelled since. The queue's own test and `check_prose.py` are run by the gate, not taken on trust. Workstation admission reads none of it; tests run its own code on the same heads.

**Replaced:** jobs argued to be out of reach are omitted by the classifier, and content that CI passed at another head is checked again.

**The runbook:** `frontier/OPERATIONS.md` is on research-ci-scope's lease because that lease was recovered from #3933's diff; its card does not list it. No command drops one path from a review lease. An integrator took it at 01:14 UTC on 24 December, so the edit waits for that lease to be finished or yielded. If yielded, `take-review` lets this session make the edit as the path's owner and yield it back. The exact text is in #3955's description. It leaves #3933's own line alone, and the two merge cleanly in either order.

**What's next:** that edit, before this merges. Independent review at the exact head. After landing: relabel pull requests in flight, check one research-only head live, and add the "after" latency to the notebook.

**Caveats:**
- Editing ab-recipe-validation.yml changes every recipe's key once, so each is validated again once.
- CI.yml and miri.yml count as release inputs: land this before a release candidate is pinned, not after.
- A head pinned for the workstation needs its label first, since the signal gate reads check-commit and ab-recipe-validation there.
- The pull request's own runs use its own copies of the workflows. Review of `.github/` changes stays the safeguard; the gate lists them.

**Incidents:** none
