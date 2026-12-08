claim: decoder-composition--pool-thread-counters
by: claude-code
outcome: partial
evidence: research/composition-probes/pool-thread-counters/README.md on research/pool-thread-counters at 7ec344f9 (frozen before any timing); 9 scorer tests; src/phase.rs part-pass test; the pool's library test with the counters compiled in; VM smoke of the whole recipe with the software pass (VALID: every counting thread flushed, one invert window a block, outputs exact)

**What was asked:** lead 0 P1 (owner, 8 December): a per-thread, per-phase core-counter run of the pool against the stream decoder at nine workers, with its own slug and i9 recipe, beside the admission-window diagnosis.
**What I found:** nothing timed yet. On the VM a part mark (one read of the thread's counter group) costs about 0.29 us; the uncounted twins price the counters' cost on the i9.
**What changed:** research branch research/pool-thread-counters, built on the admission window's e2791500: src/phase.rs gains `parts` (feature phase-counters; `MIBZ2_PART_PASS` H1, H2, H3 or SW), which splits every counting thread's counts over the timed decode into read (pool read_item, stream scanner next), front (MTF/RLE2), invert (construction and walk), finish (RLE1, CRC, output bytes) and other; marks in src/pooled.rs, src/parallel.rs and decode_owned. No new unsafe block: the existing perf_event_open wrappers are reused, with a bound check added before a group opens. A three-arm child (pool 9 and 8 workers, stream), twelve cells (each arm uncounted and with H1, H2, H3), scorer, tests and recipe bench-pool-thread-counters; this queue row.
**What's next:** ready-tag at a pin where Test and Miri pass; read back against the frozen rule: the decode-cycle gap split into DRAM stalls, L3-hit stalls, other stalls and unstalled cycles, the part carrying it, and core-counted traffic by part beside the memory controller's whole-decode bytes.
**Caveats:** core counters attribute each thread's own requests, not evictions it causes for others; a pass that cannot be scheduled without multiplexing is reported unmeasured, not voided.
**Incidents:** none
