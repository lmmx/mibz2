claim: release-0-5-21
by: claude-code
outcome: partial
evidence: #1690 (receipt, squash 84d79710); Deploy Release run 46326255365 on master 84d79710 (its verify step PASS); CI run 46326447953 on py-0.5.21 (Publish crate, Release, all wheels and sdist green); tags v0.5.21 / py-0.5.21 -> a9616449ed7a63d156fca2d3929b2ab876074d64; #1694 (post-tag queue, squash c5eff07a); ready/bench-release-scaling and ready/bench-crossover -> a9616449 (git ls-remote)

**What was asked:** take one; `brief` put `release-0-5-21` first (P1, the preflight bundle returned unread).
**What I did, by stop test item:**
- (1) master green: `Test` green on master 2089dd58 (src identical to 34160f8a) and on the candidate-equivalent branch (run 46322796910); `Fingerprint` green on 48d1dc4b (#1594's merge, the last `src/` change); `Documentation site` green on master.
- (2) and (3): from `2026-11-29-release-0-5-21-prep.md`. The §3.2 CPU, which the prep delta could not name from `env.json`, is in the artifact's `comment.md`: **AMD EPYC 9V74 80-Core Processor**, 4 CPUs on 2 cores.
- (4) read the §3.5 bundle (receipt `2026-11-29-release-0-5-21-readback.md`, independent judge PASS); `release_preflight.py verify` PASS on master 84d79710 and again inside Deploy Release.
- (5) published: crates.io max_version 0.5.21; PyPI 0.5.21 with 5 abi3 wheels (macOS x86_64/arm64, manylinux x86_64/aarch64, win_amd64) and the sdist; docs.rs `doc_status: true`.
- (6) `bench-release-scaling` and `bench-crossover` queued at a9616449 (#1694); both `ready/` tags confirmed on origin. §5a applies: #1594 is on the scanner's path.
- CHANGELOG measured notes for 0.5.21 (this PR, #1638's form); `bench/moonshot/Cargo.lock` bumped (`cargo metadata --locked` OK).
**§6a reader review:** a modest release. What's new for a reader: decoding many concatenated bzip2 streams no longer frees and reallocates a 1.8 MiB buffer at each stream boundary, which cut CPU 6–17% on multi-stream input under the allocator settings the macOS wheels use; single-stream decoding is unchanged. No existing post explains it, and it is not news by itself, so no blog change or new idea: disposition "no change".
**Still on this claim (P1, `open`):** when `release-scaling/…` and `crossover/…` for a9616449 reach `origin/evidence`: SHA-256, copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.21/`, replace the CHANGELOG's "queued" paragraph with figures and the §5a verdict (#1639's form), dequeue both, check the History page, then mark done. The §6.2 downstream bump (lmmx/wikidata-pq) is outside this session's GitHub scope. The stabilisation deferral on performance-input merges lifts now that the tag exists.
**Incidents:** none
**Utility:** 3 | v0.5.21 is published and verified; only the post-tag i9 readback remains.
