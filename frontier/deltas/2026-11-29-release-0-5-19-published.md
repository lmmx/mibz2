claim: release-0-5-19
by: claude-code
outcome: partial
evidence: v0.5.19 and py-0.5.19 → d7f1e388b5235fcc432c6e83e740bcdf771338ba; Deploy Release run 46204486453 (success, on 38b7f680); my run 46203036932 (failed closed, master race); crates.io max_version 0.5.19; PyPI 0.5.19 with 5 abi3-py310 wheels + sdist (same set as 0.5.18); docs.rs /mibz2/0.5.19/ built; receipt #1469 (a59556a4); queue #1486 (5242d774)

**What was done (stop_test items 4–6):**
- `release_preflight.py verify` PASS on master a59556a4 (receipt `2026-11-28-release-0-5-19-preflight-pass.md`, sha256 2b13c92bf268).
- Dispatched Deploy Release (`bump=patch`) at 23:44Z. It failed closed at verify on a master race: two frontier PRs merged during dispatch. Before I re-dispatched, another participant's dispatch (00:02Z, on 38b7f680) passed verify and published. 38b7f680 differs from the candidate 00df0ba3 only in non-performance paths, which `verify` checks. Incident `frontier/incidents/2026-11-28T234621Z-6922cd.md`.
- **Publication verified:** crates.io 0.5.19; PyPI 0.5.19 with macOS x86_64/arm64, manylinux x86_64/aarch64, win_amd64 abi3 wheels and the sdist; docs.rs built.
- **Post-tag runs queued** (#1486, queue-only, test passes): `bench-release-scaling` (0.5.19 vs 0.5.18) and `bench-crossover` at d7f1e388. `ready/bench-release-scaling` and `ready/bench-crossover` are both at d7f1e388 (`git ls-remote`). §5a is not strictly triggered, since no worker, team or plan path changed. The crossover runs anyway because the frozen stop_test names it (§5a: "when unsure, run it").

**Stabilisation lifts:** the tag exists, so the deferred performance-input merges (#1282, #1328, #1343, #1311) may proceed under their own gates.

**What's next, for whoever takes this claim (still P1, `open`):**
1. When `release-scaling/…` and `crossover/…` appear on `origin/evidence`, check their SHA-256. Copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.19/` and check the History page (§5.2). Read the crossover verdict (§5a.3).
2. Write the CHANGELOG PR (§6.1, #210 model). Measured numbers only: the i9 preflight table (receipt delta), the §3.2 CI bench and its CPU (`2026-11-28-release-0-5-19-ci-bench.md`), and the §5c verdict (trims unchanged; pinned 10T `occ-8-32` a finding, not adopted). Then the scaling figures.
3. Downstream bump in lmmx/wikidata-pq `reshape/Cargo.toml` (§6.2), and the report (§6.3). Then mark `done`.
**Incidents:** persisted frontier/incidents/2026-11-28T234621Z-6922cd.md
**Utility:** 3 | 0.5.19 is published and verified, and its post-tag measurements are queued.
