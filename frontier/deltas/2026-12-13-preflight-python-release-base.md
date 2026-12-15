claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: owner direction 13 December 2026 (this session), "establish incremental performance against 0.5.24, not merely 0.5.23"; `python3 bench/test_release_preflight.py` 30 tests OK; live resolution on master gives `py-0.5.24` a62c6de6

**What changed:** `release_preflight.py` now resolves the previous release from the same inventory as `release_scaling.py`'s `select_releases`, closing a discrepancy between the two.
- Both stable `vX.Y.Z` and `py-X.Y.Z` tags count.
- Matching aliases are one release, with the crate tag preferred.
- Aliases that name different commits fail closed.

Before this, the gate read only `v*` tags. Because 0.5.24's crate publish failed, it has no `v0.5.24`, so the gate compared candidates with v0.5.23 while the post-tag scaling run compared with 0.5.24. Now both use 0.5.24 (`py-0.5.24`, `a62c6de6`), the release users actually run.

The `run` step and the `verify` remote check also fetch `py-*` tags. `detect_known_regression` strips either prefix. Four new fixtures cover a Python-only previous release, crate-tag preference, conflicting aliases failing closed, and an explicit `py-` base.

**No gate relaxed.** The §3.5 rule, the crate gate before Deploy Release, §5c and every threshold are unchanged. Only the base resolves to the newer published release. Paths: `bench/` only (non-performance), so no candidate's evidence is staled by this merge.

**Consequences.**
- The packaging-only receipt at `628eb52d` (base v0.5.23, `2026-12-13-release-0-5-25-preflight-pass.md`) no longer matches the previous release, so `verify` stops accepting it once this merges. That is intended.
- The combined candidate P (after #3253) runs one §3.5 preflight against `py-0.5.24` and nothing more. The decoder at `a62c6de6` is `fad4dc5a`'s, whose VALID PASS against v0.5.23 (and `628eb52d`'s today) already covers 0.5.23 → 0.5.24, so no comparison is duplicated.
- If OSF does not merge, the packaging-only 0.5.25 needs a preflight against `py-0.5.24` before release.

**Review:** this is a change to a release gate's input, so it needs one independent review by a different agent before merge.
