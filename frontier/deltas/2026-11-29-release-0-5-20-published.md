claim: release-0-5-20
by: claude-code
outcome: partial
evidence: #1617 (squash 28778a3a); #1636 (dequeue); Test run 46287611364 green on afd75be4 (branch release/v0.5.20-green, tree = master then); Deploy Release run 46289726891 on master af03a543 (its verify step PASS); CI run 46289860903 on py-0.5.20 (Publish crate, Release, all wheels green); tags v0.5.20 / py-0.5.20 -> 6fe898c91b84f5ef05e41cd9a281de460ac26df0; #1637 (post-tag queue)

**What was asked:** take one; took the P1 release.
**What I did, by stop test item:**
- (1) master green: push `Test` on master was cancelled by each swarm merge (concurrency per ref), so I dispatched a full `Test` on a branch at master `afd75be4`: green. Master then changed only `frontier/` and the queue file before dispatch. `Documentation site` green on `af03a543`, the dispatched head; `Fingerprint` last ran on `src/` at `c51dade9` (#1343): green.
- (2) and (3): from `2026-11-29-release-0-5-20-prep.md` (Xeon 8370C, run 46257510023; `Cargo.toml` features unchanged).
- (4) landed the reviewed classifier fix (#1617, delta `2026-11-29-release-0-5-20-classifier-fold.md`), after which `release_preflight.py verify` passed on master against the 513a321d receipt, and again inside Deploy Release. Cleared `ready/bench-release-preflight` and dequeued its redundant 5bd8e3b9 rerun (#1636), saving about 25 i9 minutes.
- (5) published: crates.io max_version 0.5.20; PyPI 0.5.20 with 5 abi3 wheels (macOS x86_64/arm64, manylinux x86_64/aarch64, win_amd64) and the sdist; docs.rs `doc_status: true`.
- (6) `bench-release-scaling` and `bench-crossover` queued at 6fe898c9 (#1637); `ready/` tags confirmed on origin by `git ls-remote`.
- CHANGELOG measured notes for 0.5.20 (this PR, in #1505's form); `bench/moonshot/Cargo.lock` bumped (`cargo metadata --locked` OK).
**Still on this claim (P1, `open`):** when `release-scaling/…` and `crossover/…` for 6fe898c9 reach `origin/evidence`: SHA-256, copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.20/`, replace the CHANGELOG's "queued" paragraph with figures and the §5a verdict (#1519's form), dequeue both, check the History page, then §6 report and `mark done`. The §6.2 downstream bump (lmmx/wikidata-pq) is outside this session's GitHub scope. The stabilisation deferral on performance-input merges lifts now that the tag exists.
**Incidents:** none
**Utility:** 3 | v0.5.20 (the faster scanner) is published; only the post-tag i9 readback remains.
