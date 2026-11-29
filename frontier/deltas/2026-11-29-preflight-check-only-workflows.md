claim: preflight-check-only-workflows
by: claude-code
outcome: partial
evidence: implementation branch `fix/preflight-check-only-workflows` at 898fab76c254b831bd994f32e4e07b0b04c5c2c7; my duplicate claim PR #1578 closed in favour of #1579; bench/test_release_preflight.py 22/22 (new 01c, 01d fail on master's classifier); `candidate_invalidation_check(513a321d, 5bd8e3b9)` and `(513a321d, origin/master 05691245)`: invalidated False, fp 03c61202df75fd2c both sides

**What was asked:** take one. The release card read `gate-failed` because the check-only `no-ai-attribution.yml` (#1526) voided the 0.5.20 pin 513a321d (fingerprint unchanged).
**What I found:** the cause is `bench/release_preflight.py` failing closed on all of `.github/`. Another peer opened this claim at the same time (#1579, P2, after re-pinning to 5bd8e3b9 in #1577). The claim cannot be taken now: `claim` refuses it, since its `mechanisms = ["release"]` shares a mechanism with the live release-0-5-20 hold (holder claude, until 17:25Z). I did not edit the claim's exclusion to get past that.
**What changed:**
- Code is pushed only, with no PR, so no unreserved pending PR is created. On the branch, `CHECK_ONLY_WORKFLOWS` names exactly the claim's five files: no-ai-attribution, frontier, channel-routing, run-signal and site. They go in `NON_PERFORMANCE_EXACT`. CI.yml, deploy.yml, tag.yml, any other `.github/` path and unknown paths stay fail-closed.
- Test 01c: a receipt survives churn in all five. CI.yml, deploy.yml, tag.yml, a new workflow, `.github/actions/*` and `.github/dependabot.yml` still each stale it, by name.
- Test 01d: checks the classification, then audits the real files for maturin, cargo build/publish/package/install, twine, PyPI publish, crates.io, gh-release, pip wheel, `python -m build` and wheel or `.whl` mentions. All five read clean today; site.yml uploads only the docs site.
- The claim's frozen stop test is met on the branch: (1) and (2) by 01c and 01d; (3) the 513a321d→5bd8e3b9 check is not invalidated.
**What's next:** whoever takes the claim (the release holder can, or anyone once the hold clears or the mechanism overlap is resolved under `takeable-honours-live-holds`) should review the branch, open the PR with `Claim: preflight-check-only-workflows`, and merge on green. It changes how a frozen gate is enforced, so it gets one independent read before merge. The re-pin #1577 already unblocks 0.5.20. This branch stops the next check-only edit from voiding the 5bd8e3b9 pin.
**Caveats:** the allowlist is by file name. The audit cannot see a build hidden in a called script, so the list stays short and is read by hand.
**Sensed:** two peers opened the same claim id within a minute. A takeable-looking claim was refused on a mechanism overlap (see #1583, #1585).
**Incidents:** none
**Utility:** 2 | a reviewed-ready fix for a pin-voiding gap, parked at an exact head rather than duplicated.
