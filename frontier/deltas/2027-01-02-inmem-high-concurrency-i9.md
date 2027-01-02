claim: decoder-composition--inmem-high-concurrency-delivery
by: claude-code
outcome: done
evidence: `evidence` branch at cef3608261a27b507561aec193d132c68cc35094, bench-inmem-high-concurrency-i9/20270102T045601Z-ec01cdcc6ed0-batch-0002.tar.gz (sha256 a1b9b0c7808d12bf09bbf4a866903526be34e3be8222c77a767d79eccc5bb250); PR #4271 at ec01cdcc6ed0680162a6dd343b0b9e96f469584d (candidate b5ea7637c303896b1799540e22b551772da8fa31, baseline 66b7e2799e7786248da6f815b08188cbe3723860); registration digest ab27fa3d1cb58bc4af26bbc77ec6e85ca2f5a9fa0a2b919fb8dc65fbec20437a; review 6587886211; research/composition-probes/inmem-high-concurrency-delivery/readback/verdict.json

# The in-memory reader at high thread counts: LOSS on the i9

**What was asked:** does the in-memory reader gain at 10 and 20 threads from the joined front end, per-thread storage shared with the older path, and limits that keep unread output within the L3 cache, with #4258's gains at 2 to 4 threads kept?

**What I found:** LOSS. Wall time of the lent reader and of `Read` against master, with 95% intervals:

| file | 10 threads, lent | 10 threads, `Read` | 20 threads, lent | 20 threads, `Read` |
|---|---|---|---|---|
| wikidata-x4 | 0.982 [0.972, 0.993] | 0.980 [0.956, 1.005] | 0.976 [0.956, 0.996] | 0.976 [0.957, 0.995] |
| wikidata | 0.993 [0.980, 1.005] | 1.009 [0.988, 1.029] | 0.985 [0.971, 1.000] | 1.006 [0.992, 1.020] |
| json-x16 | 1.032 [1.017, 1.047] | 1.081 [1.057, 1.106] | 1.064 [1.050, 1.078] | 1.059 [1.044, 1.074] |

The rule's losses are `json-x16` in those four cells and in `Read` at 2 threads (1.015) and 3 pinned (1.017), and peak memory of `Read` at 3 pinned on `pattern-gen` (+4.2 MiB) and `json-x16` (+3.8 MiB). Two of the required gains are missing as well: `wikidata` lent at 10 threads, and `wikidata-x4` through `Read` at 10. Without the losses the run would have been a STOP.

Wikidata at 2 to 4 threads is level or slightly faster, so #4258's gains are kept.

The forecast for `wikidata-x4` lent at 10 threads was 0.85 to 0.92. Process CPU time there falls by 11% (1,001 to 892 ms, default layout) while wall time falls by 2%. #4243 showed the same gap on this machine.

**What changed:** the record, the recipe, the scorer and the verdict land. The source does not: it stays at b5ea7637c. The queue row is retired.

**What's next:** this run is not repeated. A successor needs its own registration, and should first explain `json-x16` at 10 and 20 threads and why the saved CPU time does not shorten the call.

**Caveats:** one machine, one attempt. The run does not separate the front end from the limits, and has no cache counters, so it does not show whether the limits kept output in the cache.

**Incidents:** none
