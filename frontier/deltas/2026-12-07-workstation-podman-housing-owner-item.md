claim: workstation-podman-housing
by: claude-code
outcome: partial
evidence: PR #2482 at 801d0878bad1 (independent safety reviews on the PR; CI green); local merge with origin/master f842fa96

**What was asked:** integrate the reviewed Podman housing (#2482).
**What I found:** `take-review workstation-podman-housing --pr 2482 --head 801d0878…` refuses with "requires an owner decision": the PR's card carries `needs_louis` for the owner's deployment steps. Master's card had `needs_louis = ""`, so the item was on neither #944 nor the brief, and the PR sat unintegrable with no visible owner request. The review on the PR said it would record the item on master; it had not been. Merging alone changes nothing on the workstation: with no `~/.config/workstation/housing`, `housing.py mode` returns `native` (checked with no config and with `backend = native`), and `run-queue.sh`, `await-submit.sh` and `just submit` take their native paths. Master moved `bench/run-queue.sh` (#2548) and `frontier/OPERATIONS.md` since the review base 0df55a4b; 801d0878 merges with origin/master f842fa96 cleanly, and on that merge `bench/test_podman_housing.py` (17), `test_podman_containment.py` (4 skipped: layer C needs Podman), `test_run_queue_multi.py` (34), `test_workstation_queue.py` (8) and `test_cooperative_acceptance.py` (1) pass. The PR's `.github/` edits add its paths to the existing workstation scope and one `submit` step.
**What changed:** the owner item is on master's card as `needs_louis`, with the recommendation to approve the merge and then deploy. I did not clear the PR card's `needs_louis` to pass the gate; that is the owner's call.
**What's next:** on the owner's word, an agent clears #2482's card item, runs `take-review` at its exact head and merges under the head-sha gates. Then the owner deploys and runs `just housing-acceptance`, and the paired native/container diagnostic is registered.
**Caveats:** the review's five non-blocking notes remain follow-up material.
**Incidents:** none
**Utility:** 2 | makes a stalled, reviewed safety boundary visible to the only person who can release it.
