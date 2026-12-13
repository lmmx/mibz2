claim: release-0-5-24-history
by: antigravity
outcome: partial
evidence: origin/evidence 0d6dd48b4b4f0f7a5c19ef0bc8ba91ba1b71b5f2 (release-scaling/run-20261209T093633Z.tar.gz, sha256 380918af63ac678dadbd4e6c8e06160d2cb2fb41fd8943c1c5a15a82941e1d29); receipt bench-release-scaling/20261209T093628Z-a165d1b87045 (6607708c6e052b8231ec8d95bcbdacdcfd7ee8cb); harness pin a165d1b870450321854e31687d9bd93eb3f3e896; tags py-0.5.24 (a62c6de6e99e3748105c1bbcc36e8893ea5d5ee0) vs v0.5.23 (76f3a3ae8208501a0b73db6a90f485efc3deaea6)
verdict: verified-imported

**What was asked:** verify the returned corrected `py-0.5.24` against `v0.5.23` release-scaling bundle, import `recorded/` into `bench/release-scaling/`, update `CHANGELOG.md` and `docs/site/benchmarks/history.md` with paired and within-mode readings, run generator and prose tests, integrate, and verify the deployed live History page.

**Verification:**
- **Digest & sidecar:** `0d6dd48b4b4f0f7a5c19ef0bc8ba91ba1b71b5f2:release-scaling/run-20261209T093633Z.tar.gz` SHA-256 equals `380918af63ac678dadbd4e6c8e06160d2cb2fb41fd8943c1c5a15a82941e1d29` in both `evidence.json` (`6607708c`) and the `.sha256` sidecar.
- **Release identities:** `commit.txt` is `a165d1b870450321854e31687d9bd93eb3f3e896` (selector fix). `console.log` logs `bench-release-scaling: py-0.5.24 against v0.5.23` and `release commits: a62c6de6e99e3748105c1bbcc36e8893ea5d5ee0 76f3a3ae8208501a0b73db6a90f485efc3deaea6`, matching `git rev-parse py-0.5.24^{commit}` and `v0.5.23^{commit}` identically. `recorded/meta.json` labels `mibz2` as `0.5.24`, the comparison binary as `0.5.23`, and `lbzip2` as `lbzip2 2.5`.
- **Byte parity:** 240/240 rows in `recorded/runs.jsonl` have `termination = "success"`, empty `err`, `out = 209700196`, and `hash = "a8830caee5c511a6"`; `console.log` reports 431 blocks, 209,700,196 bytes, 0 windows failed, and Wikidata SHA-256 checked (`82f65ace...`).

**Measured scaling (0.5.23/0.5.24 wall, >1 means 0.5.24 faster; Core i9-10900K, 10 rounds, Wikidata 210 MB):**
- **8T:** 1.077 [1.066, 1.088] (CPU 1.080 [1.073, 1.086]); wall-only classifier splits builds across modes (`slow` 10 vs `fast` 10), while CPU time and the independent §3.5 gate (`fad4dc5a`, evidence `49bee7f0`, 0.922 [0.911, 0.933] candidate/0.5.23) confirm the decoder gain.
- **10T:** 1.057 [1.034, 1.081] (CPU 1.063 [1.046, 1.081]); 10/10 fast both builds, same-mode paired 1.057 [1.034, 1.081] (4306.0 vs 4032.7 MB/s; lbzip2 10.33× slower at 414.8 MB/s).
- **16T:** 1.078 [1.043, 1.114] (CPU 1.104 [1.070, 1.138]); 10/10 fast both builds, same-mode paired 1.078 [1.043, 1.114].
- **20T:** 1.035 [1.005, 1.066] (CPU 1.063 [1.034, 1.092]); 10/10 fast both builds, same-mode paired 1.035 [1.005, 1.066] (unpaired within-fast 1.035 [0.990, 1.082]).
- **12T:** 1.037 [0.999, 1.077] (spans 1; CPU 1.063 [1.026, 1.101]); 8 fast/2 slow vs 10 fast, same-mode paired 1.021 [0.984, 1.060] (n=8).
- **1T, 2T, 4T:** flat (0.997, 0.987, 0.996; all intervals span 1).
- **lbzip2 2.5:** 7.15× slower at 1T, 9.57× at 8T, 10.33× at 10T.

**What changed:** Imported unmodified `recorded/` to `bench/release-scaling/2026-12-09-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.24/`. Updated `CHANGELOG.md` and `docs/site/benchmarks/history.md` with the measured summary, within-mode reading, and retained partial-publication and invalid-7-Dec provenance. Parent claim `release-0-5-24-a6a` crate blocker is untouched.

**Validation:** `docs/scripts/bench_release_scaling.py` (36 runs; newest `2026-12-09-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.24`), `docs/scripts/release_notes.py` (48 releases, 0.5.24 lede and summary preserved), 26/26 unit tests (`test_bench_release_scaling.py`, `test_release_notes.py`, `test_check_prose.py`), `check_prose.py docs/site/benchmarks/history.md` (reader gate PASS, hashes 0, state gate PASS), `frontier.py check` (0 errors, 0 warnings), `git diff --check`.

**Next:** Merge this PR under exact-head gates, wait for GitHub Pages deployment, verify the live History page opens on 0.5.24 against 0.5.23 in both a fresh and returning reader profile (`stop_test`), then close `release-0-5-24-history` as `done`.

**Utility:** 3 | delivers the verified 0.5.24 vs 0.5.23 i9 scaling record and within-mode analysis to History and CHANGELOG without touching the parent crate-publication blocker.
