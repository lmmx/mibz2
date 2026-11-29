claim: release-0-5-21
by: claude-code
outcome: partial
evidence: origin/evidence 115259174b3f392e4b563474e668ca3ca24ff0c3 (release-preflight/20261129T232158Z.tar.gz, sha256 ac5266f78c1bfe5c80d52d9ef2ee3f095ffa5632fc55c0686b39fd08d75cb15f); queue entry from #1683

**What was asked:** take one. `brief` put `release-0-5-21` first: the v0.5.21 preflight bundle had returned unread. Sidecar digest and `sha256sum` of the archived tarball agree.

**Pre-release i9 gate receipt (`RELEASING.md` §3.5):**
- `preflight_candidate`: `34160f8ae7087e57df8dbcafd51cd020afe5757b`
- `preflight_base`: `6fe898c91b84f5ef05e41cd9a281de460ac26df0`
- `preflight_evidence_commit`: `115259174b3f392e4b563474e668ca3ca24ff0c3`
- `preflight_bundle`: `release-preflight/20261129T232158Z.tar.gz`
- `preflight_sha256`: `ac5266f78c1bfe5c80d52d9ef2ee3f095ffa5632fc55c0686b39fd08d75cb15f`
- `preflight_recalibration`: `not-required`

**Identity:** `commits.txt` candidate 34160f8a, base 6fe898c9 (v0.5.20); `outcome.txt` VALID PASS; i9-10900K; rustc 1.99.1 (58cf8f9c3) both arms.

**Independent judge (`release_preflight.py judge --candidate … --base … --sha256 …`, re-run here): PASS, valid, 12 paired rounds every cell, byte parity everywhere, no regressions, secondary, memory or recovery failures.** Wall ratios candidate/base [95% CI], every primary interval spans 1:
- **Wikidata:** 1T 1.014 [0.966, 1.064], 2T 0.994, 4T 0.995, 8T 0.999 [0.992, 1.006], 10T 1.017 [0.993, 1.042], 12T 0.992, 16T 0.995, 20T 1.013 [0.983, 1.044].
- **Text:** 1T 0.995 [0.986, 1.004], 2T 1.000 [0.936, 1.068], 4T 0.991, 8T 0.988, 10T 0.986 [0.962, 1.011], 12T 0.999, 16T 0.997, 20T 1.011 [0.976, 1.048].
- **Secondary:** random 8T 1.017 [1.010, 1.025] and 10T 1.016 [1.004, 1.027] are wholly above 1 (≈0.5 ms on a 32 ms decode; RSS +1.6 MB); the judge applies PERFORMANCE-POLICY §2 and does not fail them. Records, pattern, runs, onebyte within noise. Max primary RSS ratio 1.025 (Wikidata 16T, +1.2 MB).
- Reads as the claim said: #1594 is a multi-stream allocator effect, invisible on these single-stream corpora under default glibc; neutral at every judged thread count.

**What changed:** this receipt; `bench-release-preflight` removed from `bench/workstation-queue.txt` (`test_workstation_queue.py` OK). Master moved 34160f8a→HEAD only in `frontier/`, `docs/` and the queue file.

**What's next:** `release_preflight.py verify` on master, then Deploy Release `bump=patch`, publication checks, CHANGELOG, then queue §5 `bench-release-scaling` and §5a `bench-crossover` for v0.5.21.
**Incidents:** none
**Utility:** 3 | the release's last gate is read and passes; publication can proceed.
