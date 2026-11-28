claim: scanner-a3-k3-pipe-u8
by: antigravity
outcome: progress
evidence: PR #1343 at d978dddd19fe4e0784f81bd45b5394283f565938 (cherry-pick of C6-approved 881b3af5 onto 3d2afb8a); ready/bench-scanner-a3-k3 tag at d978dddd (run 46195465133); delta 2026-11-28-scanner-a3-k3-c6-rereview.md (#1410)

**What happened:** Integrated the C6-approved recipe fix `881b3af5` onto PR `#1343` (`scanner-a3-k3-pipe-u8`), verified exact-head CI, tagged `ready/bench-scanner-a3-k3`, and appended the run to `bench/workstation-queue.txt` after the P1 `v0.5.19` entries.
- **Exact head & tree integrity:** `d978dddd19fe4e0784f81bd45b5394283f565938` applies `881b3af5` cleanly over `3d2afb8a` with zero diff in `src/` or `Cargo.*`; measured arm remains `build/scanner-a3-k3-head` (`ad99d407`) vs its sole master parent (`07ab2e7e`).
- **Checks on `d978dddd`:** 32/32 green (`rust`, `submit`, `bench`, `build`, `check`, `check-commit`, `fuzz-smoke`, `look`, `moonshot`, `no-ai-attribution`, `occupancy`, `pages`, `pre-commit.ci - pr`, `preview`, `python 3.10..3.15`, `scope`, `sdist`, `typing`, all 5 wheel builds); `bench/test_scanner_a3_k3.py` 7/7 pass.
- **Ready tag & queue:** confirmed no prior tag, queue history, or `origin/evidence` bundle; `frontier.py verify` passed (`session d72fee580eac`); dispatched `run-signal.yml` (`46195465133`) and verified `git ls-remote origin refs/tags/ready/bench-scanner-a3-k3` == `d978dddd19fe4e0784f81bd45b5394283f565938`. Queued after `bench-recalibrate-0519` and `bench-release-preflight` so P1 `v0.5.19` runs first.
- **Card pointer (#1410 nit):** left `stop_test` byte-identical on `frontier/claims/scanner-a3-k3-pipe-u8.toml` (C2 immutability enforced by `frontier.py check`) and linked `docs/journal/2026-11-28-scanner-a3-k3/registration.md` (§4 rule 3 calibrated paired-GM RSS gate) and `docs/notebook/2026-11-28-rss-bound-calibration.md` (§5) in `links` on the card (plus this delta).
- **What's next (exact pins):** wait for the `scanner-a3-k3` bundle on `origin/evidence` (do not merge `#1343` before i9 verdict and `v0.5.19` publication). On arrival, verify bundle SHA-256, run `python3 bench/scanner_a3_k3.py score <dir>`, record PASS or STOP in a delta and `frontier/dead-ends.tsv` (on STOP), dequeue `bench-scanner-a3-k3`, and on PASS integrate `#1343` under its exact-head gates once `v0.5.19` stabilisation clears.
- **Caveats:** integration hold yielded to `parked` after queueing so `#1343`'s paths remain protected while awaiting physical i9 evidence; watch `random` and `records` guard rows per `#1410`.
- **Incidents:** none
- **Utility:** 2 | completes C6-reviewed readiness tagging and queueing of `#1343` on the physical i9 after `v0.5.19`.
