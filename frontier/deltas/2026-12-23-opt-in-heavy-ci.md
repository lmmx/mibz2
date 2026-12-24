claim: opt-in-heavy-ci
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-23-opt-in-heavy-ci/; tests/test_ci_gate.py; .github/ci_gate.py

**What was asked:** heavy CI on request, without weakening any check (owner, 23 December 2026).

**What I found:** on 23 December pull requests used 8,739 runner minutes, 6,604 of them on heavy jobs at 94 heads that were never merged. `coord.py checks` passed a head whose heavy jobs had not run, because it judged only what it found there; with checks on request that would have passed any unlabelled head.

**What changed:** a push runs frontier, attribution and pre-commit. The `ready` label (`coord.py ready`) requests the rest for that head. `coord.py checks` now runs master's `.github/ci_gate.py`, which lists every check in `.github/ci_checks.json` as validated, omitted, pending, never run or failed, and passes only the first two. `ci_scope.py` decides relevance, unmodified, so #3933 slots in. Tests assert that the table equals the workflows, and that each guard is needed.

**Also repaired:** the site preview, whose action ignores `labeled` and so deployed nothing. And cells-gap.yml had last run on 24 November and failed on master since `just submit` began passing an absolute path. Its test now compares the file, not the spelling.

**Exceptions kept** (owner, 24 December 2026): a macOS job that no project step of ran, a queue-only diff, and a blog-only diff's `look` and preview. The gate shows each as `excepted`, never validated. A failure at the head, whatever started its run, stands until that job passes in the pull request's own run. The queue's own test and `check_prose.py` are run by the gate, not taken on trust. Workstation admission reads none of it; tests run its own code on the same heads.

**Replaced:** jobs argued to be out of reach are omitted by the classifier, and content that CI passed at another head is checked again.

**The runbook:** `frontier/OPERATIONS.md` is on research-ci-scope's lease because that lease was recovered from #3933's diff; its card does not list it. No command drops one path from a review lease. #3933's reviewer parked it at 01:27 UTC on 24 December with a repair that needs another reviewer. So this session took it with `take-review` at 01:28, made this edit as the path's owner, and yielded it once pushed. It has not reviewed #3933. #3933's own line is left alone, and the two merge cleanly in either order.

**First independent review** (6489426604, at f2193a60, not fit; all repaired):
- `coord.py checks` took `.github` and `frontier/tools` out of master but not `bench`, which #3933's classifier imports. Every research note would have needed the full suite. My own trial of #3933 had run from a whole checkout. A test now classifies from the real extraction.
- A failure in a dispatched run, or another pull request's, at the same head was in no row.
- A base changed by deleting the branch below was not seen; and "ask again" was the wrong remedy for a workflow changed on master.

**Found by merging it the documented way** (28807285, reviewed fit, gate passed): master's `coord.py checks` still said pending. `coord.py ready` straight after a push sets the label two seconds before the head's first run, so `ready.yml` took it for the earlier head's and posted a `ready` status of "not requested" that nothing corrected. Workstation admission needs every status at a pin to have passed, so a fully checked head could have been kept off the i9.

I first removed the status (28cfe900). Review 6490034895 showed that this was worse: a `coord.py` from before the gate, which every open branch has, and `continuation.py`'s `pr:` probe judge a head by whatever ran there, and pass one with only light checks. The status is what stops them. It is now posted from the runs that the label started at this head, looked at again after posting, and the job fails if it cannot say. A fork's pull request gets no status, since its token cannot write one.

**What's next:** the final exact-head review. After landing: pull requests in flight merge master, push, then ask with the label (their merge refs still hold workflows that do not listen for it), check one research-only head live, and add the "after" latency to the notebook.

**Caveats:**
- Editing ab-recipe-validation.yml changes every recipe's key once, so each is validated again once.
- CI.yml and miri.yml count as release inputs: #3952 pinned the 0.5.36 candidate (06f2cce2) first. That candidate is unaffected: its sweep runs at the pin and its checks are read there. A replacement candidate that contains this change needs a new sweep.
- A head pinned for the workstation needs its label first, since the signal gate reads check-commit and ab-recipe-validation there.
- The pull request's own runs use its own copies of the workflows. Review of `.github/` changes stays the safeguard; the gate lists them.

**Incidents:** none
