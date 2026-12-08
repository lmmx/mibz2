claim: none
by: antigravity
outcome: done
evidence: .github/ci_scope.py --self-test; #995 (97bd4416); #1020 (c9f88fb5); #1850/#1853/#1855/#1856/#1857/#1859/#1860 full-suite CI runs on editorial JSON-only diffs

**What was asked:** `take one` — every open claim was held or path-blocked, while live editorial assessment PRs (`frontier/editorial/*.json`) and notebook Markdown diffs were queueing the full 17-job decoder and packaging CI matrix.
**What I found:** `.github/ci_scope.py` (`#995`, `#1020`) was written before `frontier/editorial/`, `frontier/ledger.tsv`, `frontier/swarm.toml`, `frontier/atlas/catalog.json`, `frontier/model/receipt.json`, and `docs/notebook/` existed. Because none of those paths were in `lightweight()`, every single 8-line editorial assessment PR (and each push to `master`) fired the full `Test` and `CI` workflows (Rust, Moonshot, Fuzz Smoke, Submit, Python 3.10–3.15, typing, Linux/Windows/macOS wheels, sdist). None of those gated jobs reads any of these files (`pyproject.toml` limits pytest to `python/`, and `frontier.yml` runs `frontier.py check` plus `test_editorial_pressure.py`, `test_permutation_atlas.py`, and `test_model_pressure.py` unconditionally).
**What changed:**
- Added `frontier/swarm.toml`, `frontier/ledger.tsv`, `frontier/atlas/catalog.json`, `frontier/model/receipt.json`, `frontier/editorial/*.json`, and `docs/notebook/**/*.md` to `lightweight()` in `.github/ci_scope.py`, with positive and negative coverage in `self_test()` (executable scripts/code under `docs/notebook/` and `frontier/editorial/`, plus `frontier/convergence/fixtures.json` and `frontier/flux/*.json`, remain full-suite).
**What's next:** Future editorial receipts (135 remaining checks), notebook Markdown notes, ledger updates, and atlas/model receipt PRs now skip heavy decoder/packaging CI while keeping `frontier.yml`, `no-ai-attribution`, and `pre-commit.ci`.
**Caveats:** Touching `.github/ci_scope.py` itself triggers the full `Test` and `CI` suite on this PR; `frontier/convergence/fixtures.json` and `frontier/flux/*.json` were deliberately kept full-suite per the conservative fixture rule.
**Sensed:** GitHub Actions runner queue was saturated by editorial JSON PRs firing 17-job decoder/packaging builds on both PR and push events.
**Incidents:** none
**Utility:** 3 | removes a repository-wide CI congestion bottleneck across 135+ remaining editorial checks and all notebook/ledger/atlas/model data PRs, freeing Actions runners for release and decoder PRs.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** Tracing the Actions queue saturation back to six missing post-#995 paths in a 20-line allowlist. **Friction:** None; `editorial_pressure.py list` hit one transient open-PR query failure during exploration.
