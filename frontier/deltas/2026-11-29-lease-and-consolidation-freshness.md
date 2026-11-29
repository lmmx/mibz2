claim: lease-and-consolidation-freshness
by: antigravity
outcome: done
evidence: tests/test_frontier.py 106/106, tests/test_swarm.py + tests/test_pressure_relief.py 82/82, tests/test_continuation.py 38/38, tests/test_convergence.py 11/11; frontier/incidents/review-2026-11-28T215800Z-495942.md (resolved); frontier/incidents/2026-11-29T111000Z-7a4e1c.md

**What was asked:** Fix three frontier freshness/safety defects on `frontier/tools/frontier.py`: bound `--hours` on `claim` and `renew` to `[0.1, 24]`, hide claims with an open PR from `brief`'s consolidation candidates, and check `owned_paths` overlap for every zone.
**What I found:**
- All three stop-test clauses pass on hermetic temporary bare remotes: `lifetime()` rejects `nan`, `0`, `-1`, `0.05`, `24.01`, `1000`, `inf`, `-inf`, non-numeric and bool values while accepting `[0.1, 24]` on `claim`, `renew`, and `take_review`; `consolidation_state(..., pending=pending)` hides claims named by an open PR from both `brief` and `status` and restores them once the PR closes unmerged; smooth claims declaring `owned_paths` are refused when overlapping a live hold (and protect their paths once held), while smooth claims declaring no `owned_paths` and `--consolidate` holds are unaffected.
- Two legacy lapsed-lease tests (`test_s2_lapsed_lease_takeover_and_concurrent_takeover_race`, `test_s3_lapsed_holder_refused_verify_renew_and_post_takeover_release`) previously used `--hours -0.01` to fabricate an expired lease; updated to backdate `expires` via `write_lease`.
**What changed:**
- `frontier/tools/frontier.py`: added `MIN_LEASE_HOURS = 0.1`, `MAX_LEASE_HOURS = 24.0`, `lifetime(hours)` wired into `claim`, `renew`, and `take_review`; added `pending=()` filter to `consolidation_state()` and passed `pending` from `brief()` and `render()`; removed `zone == "striated"` guards on `owned_paths` in `claim`, `take_review`, `workstation_pressure`, `release_completion_state`, and `result_to_release`.
- `tests/test_frontier.py`: added `TestLeaseAndConsolidationFreshness` (3 hermetic tests covering all stop-test clauses); updated `s2`/`s3` lapsed-lease fixture helper.
- `frontier/incidents/review-2026-11-28T215800Z-495942.md`: updated disposition from `tracked` to `resolved`.
- `frontier/incidents/2026-11-29T111000Z-7a4e1c.md`: recorded hosted Antigravity devbox peer-swarm preflight limitation (`workspace: branch`/`share` unsupported, no non-destructive native archive); 0 peers launched, executed as bounded solo `take one` within regulation.
- `frontier/claims/lease-and-consolidation-freshness.toml`: marked `done`.
**What's next:** The out-of-stop-test follow-on noted in the claim's question (hiding unreviewed incidents whose `review-` receipt sits in an open PR in `frontier/tools/swarm.py`) remains open for a separate small `ops`/`build` claim on `swarm.py`.
**Caveats:** `brief`'s `pending` exclusion relies on open-PR `Claim: <id>` headers; PRs without a valid `Claim:` header are not matched. The `no-ai-attribution` and `frontier` CI checks run on the PR head before merge.
**Sensed:** `swarm.py regulate --arrivals 0` identified `lease-and-consolidation-freshness` as the sole eligible regulatory action (bound 1); Antigravity devbox preflight could not isolate `self` subagent worktrees (`frontier/incidents/2026-11-29T111000Z-7a4e1c.md`), so this ran as solo `take one` within regulation.
**Incidents:** persisted frontier/incidents/2026-11-29T111000Z-7a4e1c.md
**Utility:** 2 | closes three concrete frontier lease/freshness/ownership bugs that caused live duplicate consolidations and cross-zone path collisions.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** Clear frozen stop test and hermetic bare-remote test harness made every edge case directly verifiable. **Friction:** None in the claim itself; running the full 106-test `test_frontier.py` suite takes ~2.5 minutes.
