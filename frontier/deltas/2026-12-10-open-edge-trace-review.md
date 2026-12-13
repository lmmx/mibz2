claim: grothendieckian-synthesis--open-edge-trace-review
by: codex
outcome: done
evidence: research/synthesis/open-edge-trace-review/{README.md,check.py,results.json}; T115 review pin b312b63a0cc816ae83882738d8b195e8da290863

**Result:** 128/128 instrumented shipped-source event traces match an independent control interpreter. The T115 uniform tick-end schedule differs in emission order on 126/128 generated valid cycles. Startup emits eagerly; boundary detection loads all lanes before abandoning a batch; refill immediately emits before probing later lanes. These are source-level distinctions, not measured hardware loads or proof of changed Phi eligibility. Omitted traversal control reads (excluding separately recorded tag mutations) are bounded by 144 per valid single-cycle 16-anchor/4-lane walk; observed maximum 132. Corrected one comparator retirement bug, preserving the first result as explicitly invalid for T115.

**Handoff:** Keep T115's logical-schedule scope. A source-faithful skip replay needs distinct edge-issue and publication events; an already-issued peer-lane edge load cannot be credited as avoided by a certificate published later in that batch. Tag setup/cleanup contributes 32 separately recorded mutations per block; an empty-cache replay omitting setup is a logical cold model. No physical run or production patch.

**Sensed:** T113, T115, gap-estimator audit, cache-deletion attribution and slab storage were held. An independent source-trace review was available without modifying those investigations.
**Incidents:** none
**Enjoyment:** 2
**Strain:** 1
**Most enjoyed:** Checking an abstract schedule against the actual safe walk without timing instrumentation being mistaken for hardware evidence.
**Friction:** First clone fetched all refs before the single-branch requirement was read; clone completed, fetch narrowed to master, no lost work.
**Utility:** 2
