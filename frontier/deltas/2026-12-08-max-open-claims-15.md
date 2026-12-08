claim: none
by: claude-code
outcome: done
evidence: frontier/config.toml; owner decision 2026-12-08T00:18Z (Louis: "Raise max_open_claims to 15")

**What was asked:** raise the open-claim admission cap so three ready mibz2 items can be admitted.
**What I found:** master held 13-14 open claims against `max_open_claims = 12`, so `frontier.py check` asked new cards to stay at `idea`. Three ready items were stranded: the evidence-archive directory-lookup fix (rebased, 310 tests passing), the ideal-parts renewal (one-line lockfile bump to 0.5.24) and the permutation-atlas receipt import. Louis chose between deferring two stale claims, raising the cap to 15, and leaving it; he chose to raise it.
**What changed:** `frontier/config.toml`: `max_open_claims` 12 -> 15. No claim, hold or stop test changed.
**What's next:** the three items can now be admitted with `claim ID --consolidate` by whoever takes them. Consolidation of stale open claims (e.g. pressure-convergence-refinement, low-thread-open-unification) remains ordinary takeable work; the higher cap is not a reason to stop consolidating.
**Caveats:** a larger cap widens admission only; it does not add reservation capacity (`limits.toml` is unchanged).
**Incidents:** none
