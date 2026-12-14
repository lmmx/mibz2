claim: decoder-composition--pool-osf-production-dispatch
by: claude-code
outcome: partial
evidence: candidate 63fb790537a1c3de7a14a083b6d3eeb7c1c3848d; registration research/composition-probes/pool-osf-production-dispatch/README.md; recipe bench/cooperative/bench-pool-dispatch-i9.json; #3296 readback (frontier/deltas/2026-12-14-pool-osf-vs-shipped-readback.md)

**What changed:** the production port of the pool with OSF (#3311 item 1). `decode_parallel` runs the pool with nine workers wherever `StreamDecoder::new` would build the i9's unpinned eight-worker cell; everywhere else nothing changes. The fallback goes to `decode_parallel_stream`, never back into the dispatch. No `unsafe`. The §2c screen at the whole-`Vec` contract is frozen before data: 4/10/20 threads `--unpinned`, Wikidata, text and random, and a self-checking candidate arm, so the run cannot be A/A by accident.
**What's next:** an independent exact-head review of the registration (FIT TO QUEUE), green CI at the pin, then the queue card, the completion row, the queue row and the readback. After a SCREEN-PASS: CI's paired bench, the C6 review and integration for 0.5.26, re-checked composed with #3294 whichever lands second.
**Caveats:** `bench/moonshot/Cargo.lock` on master still pins 0.5.24, so the full-scope `moonshot` job fails here as it would on master; #3309 carries the fix.
**Incidents:** none
