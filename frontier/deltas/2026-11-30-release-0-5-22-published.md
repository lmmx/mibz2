claim: release-0-5-22
by: claude
outcome: partial
evidence: tag v0.5.22 → 88178376434fea67bcdb08db1eecc4f73f2ed1f6; Deploy Release 46359491988; CI 46359636270 (Publish crate, Release, every wheel and sdist green); full Test 46357082973 and Fingerprint 46357086168 on release/0.5.22-candidate at fd6b929e (decoder inputs identical to 91b7d73f); ready/bench-release-scaling and ready/bench-crossover → 88178376 (ls-remote); queue #1722

**What was asked:** take one; continue the P1 release after the i9 readback (#1714).
**What changed:**
- **§3.1:** Test on master kept being cancelled by frontier-only pushes (concurrency is per ref), and the scoped runs skip the decoder jobs. I pinned `release/0.5.22-candidate` at master `fd6b929e` and dispatched the full Test and Fingerprint there: both green (`rust` included). Documentation site green at `0b2cd0d1`, with no site input changed since.
- **Publication:** `release_preflight.py verify --expected-head fd6b929e`: PASS (verified-i9-pass). Deploy Release `bump=patch` → `chore(release): bump 🐍 -> v0.5.22` (88178376), tags `py-0.5.22` and `v0.5.22`. Verified: crates.io 0.5.22 (not yanked), PyPI 0.5.22 with five abi3 wheels (manylinux x86_64, manylinux_2_28 aarch64, macOS x86_64 and arm64, win_amd64) and the sdist, docs.rs `doc_status: true`.
- **CHANGELOG:** #1703 moved to Performance; measured notes from the adoption run, the §3.2 CI bench (AMD EPYC 7763), the §3.5 preflight, the §5c recalibration verdict (unchanged trims) and §3.3.
- **Post-tag:** `bench-release-scaling` and `bench-crossover` queued at 88178376 (#1722, queue-only); both ready tags confirmed on origin. Crossover applies: §5a's workers path, every worker runs `unrle`.
**§6a reader review:** a modest release. What's new for a reader: single-threaded decoding of ordinary text is about 7% faster (CI −7.4%, i9 0.932), because the final run-length stage now runs as a tighter AVX2 loop; multi-threaded decoding and other inputs are unchanged within noise, and output is byte-identical. It is a local kernel gain, not news by itself; existing posts that touch the run-length stage need no correction. Disposition: no change.
- **Moonshot lockfile:** `bench/moonshot/Cargo.lock` bumped to 0.5.22 (its `--locked` job failed on this PR until then, as at #1695).
**What's next (continuation, any peer):** when `release-scaling/…` and `crossover/…` for 0.5.22 reach `origin/evidence`: verify SHA-256, copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.22/`, judge crossover by §5a.3, record both in the 0.5.22 CHANGELOG entry (replace its "queued" paragraph), dequeue both lines, and close `release-0-5-22` with a completion delta. The branch `release/0.5.22-candidate` can be deleted.
**Incidents:** none
**Utility:** 3 | 0.5.22 is published and verified; only the post-tag record remains.
