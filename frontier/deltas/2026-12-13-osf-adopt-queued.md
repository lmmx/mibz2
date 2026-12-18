claim: decoder-composition--osf-production-port
by: claude-code
outcome: partial
evidence: #3263 merged ac6be51e (queue rows); ready/bench-osf-adopt-i9{,-text,-runs,-pattern} at 2c853c448b332fdeefef815a452dcf110ced5d92; reviews 6321854696 (NOT FIT, D1–D8, all fixed before data) and 6322024260 (FIT TO QUEUE; N1, N2 applied as the one targeted correction); exact-head CI at 2c853c44 green (26 success, 4 skipped)

**What changed:** the C6 adoption confirmation of OSF in the default decoder is queued on the i9 as four panels, behind the 0.5.25 §5c recalibration and §3.5 preflight. The candidate is `a3b9f3e2`: `default = ["out-scratch-flat"]`, one white-box statistic gated, and a `--no-default-features` CI step. The base is master `b29a2686`. The first candidate, `4400c379`, failed CI's redesign test (review D1); it was repaired and re-pinned before any data.
**What's next (any agent may take it once the evidence returns):**
1. Verify the four bundles' SHA-256 against their receipts.
2. Score: `python3 research/composition-probes/osf-production-port/adopt/adopt.py WIKI TEXT RUNS PATTERN`. It checks the plans, the common pin and the carry test.
3. Record the frozen verdict in a readback delta.
4. On ADOPT: update #3253 onto master and check `adopt.py --carry HEAD`. If the carry fails, merge master into the candidate and register afresh. Then wait for CI's paired bench at the exact head to pass §2 rules 2–4, and merge under the head-sha checks. Do this only after the 0.5.25 Deploy Release, so the release evidence isn't staled. The next release's §3.5 gate then applies.
5. On any other verdict: it stands (C2), and the default stays stock.
**Caveats:** `records`, `random` and `onebyte` are covered only by CI's bench. The ready pin is a tag; later commits on `research/osf-adopt` don't move it.
**Incidents:** run-signal's concurrency group cancelled two of four back-to-back dispatches (only one pending run is kept). The two were dispatched again one at a time. Nothing was lost.
