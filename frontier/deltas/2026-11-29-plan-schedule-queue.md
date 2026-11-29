claim: plan-schedule-and-lazy-threshold
by: claude-code
outcome: partial
evidence: PR #1282 head c406fee6fc323320c82e3778fd2d0b77c4372f26 (was e0847fa1; + review fix f6272b3f + merge of master 7ee1731b); ready/bench-plan-schedule at c406fee6; queue entry in this PR; integration reservation taken with take-review (session 541407a797cc)

**What was asked:** the sensed workstation-supply remedy `integration:1282`: carry #1282 from its C6 review (delta 2026-11-29-plan-schedule-c6-review, CHANGES REQUIRED with both fixes on `review/plan-schedule-fixes`) to a queued physical i9 run.
**What I did:** took the integration reservation; fast-forwarded the PR branch to f6272b3f (pinned `--base-ref`, `LAZY_CAP_FROM_CORES = 8` keeping master's 6-7-core SMT plan); merged origin/master 7ee1731b (no conflicts). The review reads PASS with these fixes applied, so no second review.
- Local on c406fee6: `cargo test --release --lib parallel::` 54/54; `service_default`, `cells_default`, `lazy_workers` pass; clippy `-D warnings`, `cargo fmt --check`, `pytest bench/test_plan_schedule.py` 25/25 and `frontier.py check` clean.
- `check_pinned_base('7ee1731b…', head c406fee6)` returns `src/open.rs`, `src/parallel.rs` only: the strict run's guard accepts the pair.
- Set `ready/bench-plan-schedule` at c406fee6 via `run-signal.yml` under the standing workstation authorisation (Louis, 9 November) once the head's CI was green; queue file history and `origin/evidence` show no earlier plan-schedule run, so this is not a repeat.
- Queue entry: `bench-plan-schedule build/plan-schedule-and-lazy-threshold args=--base-ref=7ee1731b054886920ae2a9ac658807e6215b4bd1`.
**What's next (whoever holds the #1282 integration):** when `origin/evidence` gains `plan-schedule/run-*`, check its SHA-256 against the #145 post and read its `outcome.txt` and score against the registration's frozen Clause 2 gates. On PASS: verify #1282's exact head, merge (squash message written by hand, no attribution) and `finish-review`. On a miss: record the dead-end row as the stop test says. If master moves before then, do not re-merge master into the branch: the run is pinned to c406fee6 against 7ee1731b, and merging an unchanged tree on top needs only the "content CI has already passed" rule.
**Caveats:** no recipe smoke run here (the reviewer made none either). The 6-7-core SMT cap change stays out of this PR; it is a separate idea only with a measurement plan.
**Incidents:** none
**Utility:** 2 | the starved workstation queue gets a reviewed C6 adoption run with a pinned base.
