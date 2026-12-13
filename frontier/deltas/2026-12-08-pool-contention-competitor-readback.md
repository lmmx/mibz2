claim: decoder-composition--pool-contention-competitor
by: claude-code
outcome: partial
evidence: receipts/bench-pool-contention-competitor/20261208T142325Z-199156f1e366 (evidence d63fd66e, bundle sha256 15b63e2a verified, pin 199156f1); research/composition-probes/pool-contention-competitor/{readback.md,findings.tsv,readback_posthoc.py}; frozen physical.py score at the pin reproduces score.json and outcome.txt byte-identically

**What was asked:** run 20261208T181813Z-ab99f2: read back the returned injection-test receipt with #2888's frozen scorer and carry the verdict into lead 0.
**What I found:** VALID, UNREPRODUCED. The default's invert DRAM stall excess over window 9 is +82.9 [+78.9, +86.8] core-ms. Output stream PARTIAL 41% (PREFETCH-LOST, few extra misses), capacity PARTIAL 39% (demand misses x4.0, NOT-RESIDENT), cold reads PARTIAL 14% (PREFETCH-LOST). No class reaches half. Post hoc: the default shows both the capacity signature (many more demand misses) and the streams' (lost prefetch); bandwidth near the default's gave only 41% of its stall; the read-only capacity aggressor alone pushed 82% of the default's write excess to DRAM.
**What changed:** readback, findings and post-hoc script in the probe; lead 0 carries the result and the SCORE line (0 ms of the 16 moved).
**What's next:** register the combined dose frozen for UNREPRODUCED (+read+write at window 9 against the default) together with +cap+write using a capacity aggressor sized to stay resident, same pin and passes, frozen before data; the representation-under-contention test now has a measured target (the capacity-shaped demand-miss rise).
**Caveats:** aggressors are analogues in the construction-oracle cell; core-ms use the counters run's 4.905 GHz clock, since this run has no uncounted twins; the post-hoc items were not frozen.
**Incidents:** none
**Utility:** 3 | rules out any single competitor class at the default's rates and points the next test at eviction plus prefetch loss together.
**Enjoyment:** 4. **Strain:** 2.
