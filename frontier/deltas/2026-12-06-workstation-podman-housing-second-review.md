claim: workstation-podman-housing
by: claude-code
outcome: blocked
evidence: PR #2482 head 801d0878bad122e6624f627123f74a9a97ef018a; review comment https://github.com/lmmx/mibz2/pull/2482#issuecomment-7460058244; incident 2026-12-06T152942Z-6421ae

**What was asked:** preference swarm 20261206T151528Z-0053b0: an independent safety review of #2482, and its integration where that is eligible.
**What I found:** a second independent review at the exact head, done without reading the first, reached the same verdict: no blocking safety finding. The host never runs the pin's code, configuration or git once a container can write; untrusted outputs (bundle, results, cargo home) are parsed without following links; vendoring treats Cargo.lock as data; the probe refuses before the `ran/` marker on any capability, memory, swap, PIDs, network, environment or mount difference; nothing falls back to native. Hermetic suites: 17 passed, 4 skipped (layer C needs real Podman). All CI is green at the head. Master has not drifted on any file the PR touches.
**Non-blocking notes** (on the PR): `pin_bytes` does not check for a symlinked parent (the bytes are only digested); `publish_batch`'s `bundle.sh` inherits `staging/src` as cwd (safe because `commits.txt` is always written first); orphan removal by label also catches containers the owner starts by hand; no `--timeout` on the housed atomic run, as native; a launch failure after the marker costs one attempt.
**Why not integrated:** every acquisition path refuses. `take-review` refuses because the head card carries `needs_louis` (the post-merge deployment steps). `claim` and `claim --consolidate` refuse because a PR is pending. `--recover` does not apply, because the head card declares `review`, `pr = 2482`. Master's card shows `needs_louis = ""`, so the item does not reach #944. Incident 6421ae records the gate and three remedies.
**What's next (owner):** merge #2482 at exact head 801d0878 (`coord.py head-sha` before and after), or move the deployment request off the head card so an agent can `take-review`. Then follow the card's deployment steps 1–4 on the workstation; `just housing-acceptance` (layer C) is the first physical check.
**Incidents:** none new (6421ae already covers the gate).
**Utility:** 1 | the review requirement is met twice; integration waits on the owner.
