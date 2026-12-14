claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: master 87130d53; bootstrap-recovery-admission is done (#2291); #3221 merged

**Decision (consolidation):** retain, narrow and admit (`blocked` to `open`). The block was stale: the claim's only dependency is done. The 14 December owner decisions (decisions.md, "throughput takes precedence" item 3, and the 0.5.26 campaign item 4) place the mechanical implementation of the amended PERFORMANCE-POLICY §2 rule 4 on this claim. The question is narrowed to that obligation, in four slices: (a) the sensor; (b) the §3.5 release preflight, so `bench/release_preflight.py` and its test join `owned_paths`; (c) `bench/two_arm.py`, by a dated switch that leaves frozen verdicts replaying; (d) ingestion of fresh benchmark evidence. The frozen stop_test and done_when are unchanged. Slices (a) and (b) are implemented in #3313, which needs independent review under RULES O2.
**Incidents:** none
