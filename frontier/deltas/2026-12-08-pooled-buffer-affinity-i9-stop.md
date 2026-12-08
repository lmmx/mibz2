claim: pooled-buffer-affinity-i9
by: claude-code
outcome: done
evidence: receipts/bench-pooled-buffer-affinity/20261208T040128Z-762d4c51bd48/ (bundle sha256 a7ccb013, evidence 2b19a283); pin 762d4c51; registration research/pooled-division/buffer-affinity/README.md at #2802

**What was asked:** land the owner's writer-affine output-recycling patch for the whole-block pool as a research PR, and get its i9 wall and DRAM comparison at 8 and 9 workers against the current pool.
**What I found:** the patch landed unchanged (#2802) with a frozen four-arm recipe, queued at a green pin (#2804) and run at once. VALID and decisive: affinity is slower and moves more DRAM at both counts (8W 1.0159, +0.607 GB; 9W 1.0309, +0.734 GB per decode), although it cuts foreign-writer reuse from about 75% to 12-15%. Fresh picks, clock and RSS unchanged.
**What changed:** the patch, its recipe and result in research/pooled-division/buffer-affinity/; claim done; dead-ends row; the queue line is retired in a separate queue-only PR.
**What's next:** nothing on this lever. The likely reading (untested) is that LIFO hands out the buffer the consumer just read, still in L3, while affinity reaches for an older, evicted one; a pool seeking fewer bytes should keep LIFO recency.
**Caveats:** the cell is the full pool decode (about 150-170 ms), not the oracle-crossing pool8 cell; no cache counters were taken, so the explanation is not established.
**Incidents:** none
**Utility:** 2 | closes the owner's buffer-affinity lever on the target machine with a clean, replicated-direction STOP.
