claim: release-0-5-23
by: claude
outcome: partial
evidence: origin/evidence 3f8664f91f95fc5d359ff3fce7f4b89cfcbf0b64 (release-preflight/20261201T002940Z.tar.gz, sha256 e3f5abab9eafe1cb4e24b7d3af57d66ea9514727068abf0f3307a2d27483ce7b); origin/evidence 9b1d9dc2d2042e2f6c4fe0015edbe8ba536cffc8 (recalibrate-0523-r3/run-20261130T232347Z.tar.gz, sha256 9aab8b80838849043c43bddd4fbcc9fab746b1efacd6940575d0a6bab975b5f1)
verdict: preflight-pass

**What was asked:** a release-scoped run to publish 0.5.23. Read the physical §3.5 preflight that returned at 00:29 GMT for candidate `58a0dd2d` against `v0.5.22`, and integrate the orphaned recalibration readback (#1978).

**Pre-release i9 gate receipt (`RELEASING.md` §3.5):**
- `preflight_candidate`: `58a0dd2d7feee721b19decff44f4606cdb152ecb`
- `preflight_base`: `88178376434fea67bcdb08db1eecc4f73f2ed1f6`
- `preflight_evidence_commit`: `3f8664f91f95fc5d359ff3fce7f4b89cfcbf0b64`
- `preflight_bundle`: `release-preflight/20261201T002940Z.tar.gz`
- `preflight_sha256`: `e3f5abab9eafe1cb4e24b7d3af57d66ea9514727068abf0f3307a2d27483ce7b`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `58a0dd2d7feee721b19decff44f4606cdb152ecb`
- `preflight_recalibration_evidence`: `9b1d9dc2 recalibrate-0523-r3/run-20261130T232347Z.tar.gz (sha256 9aab8b80838849043c43bddd4fbcc9fab746b1efacd6940575d0a6bab975b5f1)`

**§3.5 physical i9 preflight: VALID PASS, independently re-judged.** The tarball's `sha256sum` matches its `.sha256` sidecar and the evidence commit message. `commits.txt` names candidate `58a0dd2d` and base `88178376` (v0.5.22). `outcome.txt` reads `VALID PASS`. `bench/release_preflight.py judge` on the archived tarball returns `PASS (sha256 e3f5abab9eaf)`. `preflight.json` lists no problems, regressions, secondary, memory or recovery failures, with `parity_ok: true`. The bundle holds 744 rows (12 paired rounds) on an i9-10900K. `inputs.txt` records `profile=release`, `features=default`, empty `rustflags` and `disallowed_env`, and `rustc 1.99.1 (58cf8f9c3)` for both arms. Candidate/base wall ratios [95% CI]:
- **Wikidata:** 1T `0.9798 [0.9521, 1.0084]`, 2T `1.0009 [0.9824, 1.0198]`, 4T `0.9974 [0.9788, 1.0164]`, **8T `0.8795 [0.8696, 0.8895]`** (CPU `0.8901`), **10T `0.8947 [0.8887, 0.9007]`** (CPU `0.8972`), 12T `0.9296 [0.9116, 0.9480]`, 16T `0.9240 [0.8878, 0.9617]`, 20T `0.9113 [0.8666, 0.9584]`. RSS ratio 0.945 to 1.024 (largest +1.6 MB at 4T).
- **Text:** 1T `1.0036`, 2T `0.9952`, 4T `1.0045`, 8T `0.9936 [0.9656, 1.0224]`, 10T `0.9820 [0.9488, 1.0163]`, 12T `0.9848`, 16T `1.0059`, 20T `0.9879`. Every interval spans 1, so the text regression at 10T fixed in `c0e9725a` stays fixed.
- **Secondary corpora:** onebyte, pattern, random and records all span 1. Runs 8T is `1.0210 [1.0050, 1.0372]`, within the secondary bar of 1.05, with CPU `1.0040` and RSS `-0.2 MB`. The judge counts no secondary failure.

**Freshness:** `git diff 58a0dd2d..HEAD` on this branch, which is master `2aeae97` plus #1978, touches no performance input (`src/`, `python/`, `Cargo.toml`, `Cargo.lock`, `pyproject.toml`, `build.rs`, `examples/ab.rs`). §5c is the recalibration receipt from #1978, at this decoder pin: both families retained every shipped setting.

**What changed:**
- Recorded this receipt.
- Removed the completed `bench-release-preflight` line from `bench/workstation-queue.txt` (`test_workstation_queue.py` OK).
- Updated `release-0-5-23`'s next action.
- Carried #1978's commit `3f2ab64a` unchanged, and closed #1978 as superseded. Its producer had departed and its hold expired at 08:24 UTC. Its card still named #1933, and `take-review` refused it with "has not declared this claim ready for handoff". I did not push to its branch, so as not to change another agent's PR.

**What's next:** `verify` on master after merge, then `Deploy Release` (`bump = patch`), verification on crates.io, PyPI and docs.rs, `CHANGELOG.md`, and post-tag `bench-release-scaling` and `bench-crossover`.
**Caveats:** this PASS covers `58a0dd2d` and any master whose performance inputs are byte-identical to it.
**Incidents:** none
**Utility:** 3 | reads and disposes the release's last unread hardware gate, unblocking publication.
