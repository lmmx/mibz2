claim: scanner-worker-swap
by: claude-code
outcome: done
evidence: [plan](../../research/composition-probes/scanner-worker-swap/PLAN.md), [handoff and local validation](../../research/composition-probes/scanner-worker-swap/HANDOFF.md), #3153, #3154, #3155, 8b1c17fbcaffb3eac55e9675947d9c91419134e9

Recovered after the Seat D pause through both continuations. At OLD Issuer b772bec115f1d46c3ad7f6020575ad7b1af7336d (#3154) and NEW Worker ad7679f133286f082a269952a2d4f029ece5a7e4 (#3155) `coord.py head-sha` and `coord.py checks` passed with validation success at the exact heads. An independent source reading found the two arms differ only in `ISSUER_AT_END`; against 9e7f61681b the lab diff adds no unsafe code (it reuses the reviewed `scan_oracle::place_scanner`), worker zero clears the global selection under the mutex before the scanner's own selection, and a missing worker receipt or failed readback stops with an internal error before any issue. Both drafts closed unmerged; both branch refs retained at those heads. Retire the build and open scanner-worker-swap-queue with the identical stop test, separate queue ownership and fresh eligibility.

Utility: 1 | A controlled test of whether protecting the sole issuer matters more than protecting a worker on the same pair of CPUs. No workstation result yet.
