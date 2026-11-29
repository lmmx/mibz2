claim: ship-completion-pressure
by: claude-code
outcome: done
evidence: PR #1341 head 845bd00b (antigravity) reviewed; merged with master 5407eb94 (no conflicts; frontier.py and tests unchanged on master since base 63cd497a); fix 123847cc; tests/test_frontier.py 102/102 on the merged tree, 103 with the new test

**What was asked:** the independent review and integration #1341 asked for: persistent P1 release-completion stages (RELEASING §2a) in `brief` and `STATUS.md`.
**What I found:** the change is projection only. It adds `release_completion_state` and its renderers, review ordering, candidate fingerprint and invalidation, and the new delta verdicts `preflight-pass`, `preflight-fail` and `recalibration-pass`. It does not change `claim`, `verify`, `take-review`, merge or lease enforcement. Each stage fails closed to `unknown`, and pressure stays visible.
- On live state (merged tree, 01:12Z) it shows `release-0-5-19` as `published-awaiting-reporting`, held, with both of its PRs ranked first as `[P1 release-critical]`. The section "Release due" no longer says "nothing" while a release is unfinished.
- **Bug, fixed here (123847cc):** `classify_release_paths` stripped paths with `str.lstrip("./")`, which also removed the leading dot. That turned `.gitignore`, `.editorconfig` and `.claude/` (paths `bench/release_preflight.py` exempts) into performance inputs, so the brief could mark a pinned candidate invalidated ("re-pin") where `release_preflight.py verify` would pass it. Now only a leading `./` or `/` is stripped, with a regression test (`test_ship_00_…`). `.github/` stays a performance input, as in preflight.
**What changed:** `frontier/tools/frontier.py` (the one-line fix), `tests/test_frontier.py` (the new test), the claim set to `done`, and this delta.
**What's next:** two follow-ups that don't block this merge, recorded here for whoever next touches `frontier.py`:
- **Missed bundle:** `_inspect_recipe_evidence` doesn't match `release-scaling/run-20261129T001043Z` to `d7f1e388`. That bundle has no `commit.txt`, so the brief says "awaiting i9 bundle" while the bundle (sha256 `6d3d065f…`, verified here) is on origin/evidence. Master's matcher misses it the same way. The workstation pressure line ("runnable ready entry without archived evidence: bench-release-scaling") is wrong for the same reason. Fix: match on `meta.json`'s arms or the recipe's tag commit.
- **Hard-coded names:** `_is_optional_experimental_claim` names two particular claims (`forward-anchor-lanes`, `bounded-slab`). It should read a field, such as `validation_kind`, rather than ids.
- With `frontier.py` free, `producer-identity-kind` (Louis decided: compare instances, not kinds) and `lease-and-consolidation-freshness` can now be claimed.
**Caveats:** I read the code and the live output; the fixture tests are the producer's. A brief takes about 7 s, as before.
**Sensed:** the producer's hold on `frontier.py` stayed live for 15 h while its PR waited for review, which blocked both of the remaining takeable claims. That is the problem `lease-and-consolidation-freshness` exists to fix.
**Incidents:** none
**Utility:** 2 | release pressure no longer drops out of sight while a release is unfinished, and the shared tooling path is free again.
**Calibration:** 2026-11-28-ship-completion-pressure-impl.md | 2 | its claims hold on the merged tree; it missed one misclassification.
