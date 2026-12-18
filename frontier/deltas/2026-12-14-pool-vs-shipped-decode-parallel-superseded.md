claim: decoder-composition--pool-vs-shipped-decode-parallel
by: claude-code
outcome: dropped
evidence: #3297 at 58d23a6c (NOT FIT TO QUEUE, review 6323378343, reviewer instance d73c413dda7f0dff); frontier/deltas/2026-12-14-pool-osf-vs-shipped-readback.md (#3296, VALID, PORT-WITH-DISPATCH); frontier/deltas/2026-12-14-pool-adaptive-dispatch-readback.md (#3340, BLOCK); #3317 (frozen §2c FAIL)

**What was asked:** #3297 registered, before data, the whole-block pool (`decode_pooled`) against the shipped `decode_parallel` on one contract, `&[u8]` in and one `Vec<u8>` out, on the i9. Its author departed; the exact-head review found it not fit, and it was left registered and unqueued as the whole-`Vec` follow-up to be measured after #3294 (first-touch).
**What I found:** that follow-up has since been measured, twice, under frozen rules and at exactly the contract #3297 named, with first-touch in master's `decode_parallel`: #3317 (the pool at the unpinned 10-thread cell, §2c FAIL on text) and #3340 (the pool size-gated and assembled first-touch, BLOCK: text ×8 1.13–1.14 at 10/20T, Wikidata ×1 1.01 with the pool's extra CPU buying nothing). #3340's readback names why: under the whole-`Vec` contract, producing 210 MB of fresh output bounds wall time, not decoding. Running #3297's unchanged recipe now would repeat a failed configuration, which the owner's 14 December campaign direction rules out.
**What changed:** #3297 is closed unmerged as superseded; its branch, its review and its registration text stay on origin. Its reservation is released (`cancel-review`). No measurement, verdict or queue entry changes; every frozen verdict above stands.
**What's next:** nothing here. The open directions #3340 names (blocks placed straight into the output; lent delivery through `BzReader`'s `fill_buf`) are distinct investigations, and the placed route is already held (`decoder-composition--whole-output-parallel-placement`).
**Caveats:** #3297's own description still says it is the one queued run; this delta on master is the authoritative record.
**Incidents:** none
**Utility:** 1 | Clears a stale CODE RED integration obstruction by recording that its question was answered, without spending machine time.
