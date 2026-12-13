claim: scanner-worker-swap-queue
by: claude-code
outcome: progress
evidence: receipts/bench-release-scaling/20261213T015622Z-ad7679f13328/ on origin/evidence, #3158, #3159, 67aa05c1f6e4bf461c6c4a4939a1e6a8fe346991

The first signal at NEW ad7679f133286f082a269952a2d4f029ece5a7e4 started at 01:56:22Z and ended at 01:56:30Z with exit 1. It produced no evidence receipt or bundle, so nothing was timed. `bench/await-submit.sh` fetches only the queued branch, `research/worker-takes-end`. The recipe then runs `git rev-parse --verify "$OLD^{commit}"`. OLD b772bec115f1d46c3ad7f6020575ad7b1af7336d is a sibling on `research/scanner-takes-end`, not an ancestor. In the #3152 pair, End was the parent of Inner, which is why that run could resolve OLD. A fresh clone that fetches only that branch reproduces the unresolved OLD. The workstation log is not readable from here, so this cause is inferred from the receipts and the recipe; it is not observed. The ran-marker now refuses that commit on the workstation.

Rescue, distinct from a retry: NEW is 67aa05c1f6e4bf461c6c4a4939a1e6a8fe346991 on `research/worker-takes-end-after-issuer`. Its tree is identical to green ad7679f1 (`git diff --stat ad7679f1 67aa05c1` is empty), and its parent is OLD b772bec1, which is green and unchanged. Under the OPERATIONS content-CI rule, no check reads the difference. A single-branch fetch resolves both pins. The test, arm order, widths, rounds, the 1.100 decision rule and the limit of one measured attempt are unchanged. Readback names 67aa05c1 as NEW. The retained refs `research/worker-takes-end` and `research/scanner-takes-end` are untouched.

Utility: 1 | Preserves the single paid role transposition after a harness lineage failure that occurred before timing.
