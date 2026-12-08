claim: release-0-5-23
by: claude
outcome: partial
evidence: Deploy Release run 46622896687 (master 2d6e79f9); release commit 76f3a3ae8208501a0b73db6a90f485efc3deaea6 (tags v0.5.23, py-0.5.23); CI run 46623227933; origin/evidence 3f8664f9 (preflight sha256 e3f5abab)
verdict: published

**What was asked:** a release-scoped swarm to publish 0.5.23, through package verification and the post-release benchmarks.

**What I did:** read the physical preflight (VALID PASS) and merged its receipt with #1978's readback (#1984). `bench/release_preflight.py verify` passed on master. I dispatched Deploy Release (`bump = patch`), verified the publication and queued the post-tag runs.

**Gates (RELEASING §3):**
- §3.1: Test succeeded on master `e02d53c5`. Documentation site succeeded on `83507c52`. The only change between them is in `frontier/`.
- §3.2: paired CI Benchmark `46462303211` on `c0e9725a` (AMD EPYC 9V74). From there to the candidate, only `.github/ci_scope.py` changed, which the bench does not read.
- §3.3: the only retention-note change since v0.5.22 is `forward-anchor-lanes`. It is now a no-op compatibility alias, kept while recipes pass it. No feature is due for removal.
- §5c: both families kept the shipped settings (evidence `9b1d9dc2`).
- §3.5: VALID PASS (`3f8664f9`). Receipt: `2026-12-01-release-0523-r3-preflight-pass.md`.

**Dispatch:**
- The first Deploy run (`46622596554`) failed closed in its own `verify` step with "master race detected": #1982 and `2d6e79f9` merged during the dispatch. Nothing was bumped or tagged.
- `2d6e79f9` changes only `frontier/` files. `verify` passed on it, and the second dispatch succeeded.

**Publication:**
- **crates.io:** 0.5.23, published 10:08:05Z, not yanked.
- **docs.rs:** `doc_status: true`.
- **PyPI:** 0.5.23, with the same six files as 0.5.22 (manylinux x86_64 and aarch64, macOS x86_64 and arm64, win_amd64, sdist).
- **Wheel failure (class B):** the first CI run's linux x86_64 wheel failed in setup. The maturin download returned 431 bytes, not gzip. Re-running only that job succeeded, and the `Release` job then published to PyPI.
- **Smoke test:** a clean venv installed `mibz2==0.5.23` from PyPI and round-tripped a 1.1 MB bz2 stream.

**Post-tag (§5, §5a):** #1988 queues `bench-release-scaling` and `bench-crossover`. Run-signal runs `46624641720` and `46624645838` succeeded. `git ls-remote` shows `ready/bench-release-scaling` and `ready/bench-crossover` at `76f3a3ae`. Continuation `release-0-5-23--read-release-scaling` waits on `evidence:bench-release-scaling@76f3a3ae`.

**CHANGELOG:** measured notes from the gate are added under 0.5.23's Performance section. **Moonshot lockfile:** the version bump left `bench/moonshot/Cargo.lock` at mibz2 0.5.22, so the `moonshot` job failed under `--locked` (class A, from the release commit). It is bumped to 0.5.23 here, and `cargo metadata --locked` passes.

**What's next:** when the bundles return, verify their digests. Record `recorded/` under `bench/release-scaling/` with the within-mode clock analysis, and check the live History page. Record the crossover verdict, put both in CHANGELOG, retire both queue lines and close `release-0-5-23` (stop_test 7 and 8).

**Incidents:** none (the class-B wheel failure and the Deploy race are recorded here; each failed closed and was retried once after its cause was checked)
**Utility:** 4 | ships the four-lane forward walk: 7–12% faster on Wikidata at 8–20 threads on the i9.
