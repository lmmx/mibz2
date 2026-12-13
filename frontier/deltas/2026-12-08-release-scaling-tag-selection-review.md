claim: release-scaling-tag-selection
by: antigravity
outcome: done
evidence: PR #2925 head be1a45ba1445d8a1e0dffff0b4619773bbba9cea; real origin tag inventory check (py-0.5.24 a62c6de6 against v0.5.23 76f3a3ae)

**Adversarial review and recovery of PR #2925:** verified the real `origin`
`v*`/`py-*` tag inventory (all 46 paired tags `0.1.0..0.5.23` share peeled
commits; `0.5.24` has `py-0.5.24` only at `a62c6de6e99e3748105c1bbcc36e8893ea5d5ee0`,
selecting `py-0.5.24` against `v0.5.23` with labels `0.5.24` and `0.5.23`).

**Defects found and fixed:**
- `select_releases` raised on any conflicting `vX.Y.Z`/`py-X.Y.Z` pair across
  the full repository history, which would permanently break future automatic
  release-scaling runs (e.g. `0.5.26` against `0.5.25`) or an explicitly
  disambiguated `NEW=py-0.5.24` if `0.5.24` ever acquires a divergent crate tag.
  Scoped conflict refusal to the versions actually selected automatically for
  `NEW` and `OLD` (conflicting latest or predecessor still fails closed before
  timing). Added three regression tests in `bench/test_release_scaling.py`.
- `release_version` returned `tuple(map(int, match.groups()))` (`tuple[int, ...]`
  under static typing) for a `tuple[int, int, int] | None` annotation; changed
  to an explicit 3-tuple.
- Merged current `origin/master` (carrying #2913's `fix-eof-ws` exclusion for
  verbatim exchange archives) to recover PR #2925's stale-base `pre-commit`
  failure.

**Validation:** 11/11 tests in `bench/test_release_scaling.py` and 3/3 tests in
`docs/scripts/test_bench_release_scaling.py` pass; `ruff check`, `ruff format
--check`, `frontier.py check` (0 errors, 0 warnings), and `git diff --check`
pass. The exact corrected-run handoff (`py-0.5.24` against `v0.5.23`) and
`release-0-5-24-history` (#2923) remain unblocked once integrated.

**Utility:** 2 | recovers PR #2925 from stale-base pre-commit failure and prevents historical alias divergence from bricking future release-scaling runs.
