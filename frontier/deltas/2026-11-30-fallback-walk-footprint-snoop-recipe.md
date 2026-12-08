claim: fallback-walk-footprint
by: claude-code
outcome: partial
evidence: docs/journal/2026-11-30-text-walk-snoop/registration.md; bench/text-walk-snoop.sh; bench/counters.py (`snoop`, `raw`, `relabel`, `SNOOP_RULE`); bench/test_counters.py 26/26

**What was asked:** take one. CODE RED's only remedy (admitting `ideal-parts-model-renewal`) and the review of #1741 were both already held, so I took this claim's next deliverable instead: the question (3) cell, frozen before data.
**What I found:** (1) left two mechanisms that fit the same counters, sharing and contention. Sharing means cross-core transfers, so snoop hits rise. Contention means the shared L3 and ring are slower, so latency rises at the same traffic. Skylake-family PMUs separate them with retired-load sources (`MEM_LOAD_L3_HIT_RETIRED.XSNP_*`) and L2-miss demand-read occupancy (`OFFCORE_REQUESTS_OUTSTANDING`). perf's symbolic names for the snoop events changed across releases, so they go in by encoding with `name=`.
**Decision (C1a, frozen before data):** the same four cells and regime as (1), with 12 reps. The verdicts are NO-CLIFF, SHIFTED, IN-CORE, SHARING, CONTENTION and UNLOCATED; their thresholds are in the registration. SHARING takes precedence over CONTENTION, because snoop hits raise latency too. IN-CORE guards against both: if waiting on L2 misses does not cover 40% of the added CPU, neither mechanism is the cause.
**What changed:**
- `bench/counters.py`: the `snoop` set (`walk` plus 4 groups), `raw`/`label`/`relabel` (counts keyed by `name=`, falling back to perf's order), `parse_perf` rejoining a raw spec's commas, `cores --events snoop` with `SNOOP_RULE`. `walk` and `cores` scoring are unchanged.
- Tests for each verdict, the order fallback and an unsupported event.
- `bench/text-walk-snoop.sh`, `.just/text-walk-snoop.just` and the Justfile import.
- The registration, and this claim's dated note.
**What's next:** merge, set `ready/bench-text-walk-snoop` at the merge commit (`run-signal.yml`) and add the queue entry, then read the bundle back under the frozen rule.
**Caveats:** no data yet. The VM has no perf, so the encodings were exercised only by a stub. An encoding the i9 rejects VOIDs the run cleanly (about 10 minutes lost). `OFFCORE_REQUESTS_OUTSTANDING` has SKL errata under SMT; the cells pin one CPU a core, so the siblings stay idle.
**Incidents:** none
**Utility:** 2 | the next discriminating cell for a measured 11% text wall cliff, which keeps the workstation queue supplied.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** making SHARING and CONTENTION into a decision that their shared latency signal can't confuse. **Friction:** the first two picks were held seconds before me.
