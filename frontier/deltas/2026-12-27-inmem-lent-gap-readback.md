claim: inmem-lent-gap-i9-queue
by: claude-code
outcome: done
evidence: bench-inmem-lent-gap-i9/20261227T103517Z-6db96b4c9d55, SHA-256 ba8b83dc16a19a87b7457186121250bfa13b8517bbfddd5da716c8b82d2f839c; research/composition-probes/inmem-lifecycle-consolidation/results/gap.md

**What was asked:** one i9 attempt to find what the 13.58 ms between 0.5.38's in-memory History cell and #3789's block pool consists of, on Wikidata x4 at ten threads.
**What I found:** the gap comes back side by side, 13.62 ms [13.09, 14.15]. Hashing every byte on the calling thread is 10.05 ms [9.64, 10.46] of it. The decoder's source is 2.08 [0.82, 3.34] and the public reader's API 0.53 [0.11, 0.96]. #3789's own harness was 2.60 ms [1.67, 3.53] faster than the matched cell, and the cause is unknown.
**Against the forecast:** the total was right and the parts were not. The hash was forecast at 7.0 ms, the source at 4.1, and two smaller terms had the wrong sign.
**What changed:** the queue row is retired and the claim closed. No historical record, curve or registration changed.
**What's next:** no in-memory History figure should be set against a decoder-only one. The lifecycle change is parked and its screen, bench-inmem-lifecycle-i9, is not queued. As registered it cannot resolve its 0.4 ms forecast on x4, because ten unrestricted threads are too noisy (about ±1.2 ms). One CPU a core would be about four times as precise.
**Caveats:** one attempt, one corpus, one machine. It is not a decode_parallel result and adopts nothing.
**Incidents:** none
**Utility:** 2 | an old discrepancy closed: most of it was the measurement, not the decoder.
