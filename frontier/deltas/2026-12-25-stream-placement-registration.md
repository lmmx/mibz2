claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: partial
evidence: PR #3923; research/composition-probes/stream-source-pool/placement/README.md; frontier/deltas/2026-12-25-stream-dispatch-readback.md

# One more i9 test of the pool: text given back whole, and one CPU a core

`bench-stream-dispatch-i9` rejected 30e6b3e3 on text at 8 and 16 threads. That verdict stands. Louis chose one more test of a repaired build on 25 December.

- **Text.** The feeder gives the source back, with the first chunk it read, and today's reader is built over it exactly as `parallel_with` builds it. In the rejected build the stream decoder read on from the pool's feeder.
- **One CPU a core.** `stream_pool_plan` now also admits that placement from 8 threads, where the pool passed by name in the last run. The release-scaling contract measures it at 8 and 10.
- **The base** is master with #4025's faster scanner, so the pool's gain is measured over it, not added to it.
- **The test `hands_over`** depended on the feeder outrunning the decoding threads, and failed about once in 130 runs under load (review 6506683638). It now reads the deciding run in one chunk: 269 of 269 passed under the same load.
- `bench-stream-placement-i9` is registered: the same limits, 48 rounds for text on shared cores, both placements judged, and a count of how much each decode's cores were shared.

**What is next:** independent review of the exact head, CI, a queue row.

incidents: none
