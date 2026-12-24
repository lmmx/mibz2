claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: progress
evidence: PR #3923; research/composition-probes/stream-source-pool/shape/README.md

# The file pool takes the stream decoder's shape while blocks walk

After NONE from `bench-stream-pool-gate-i9` (`2026-12-24-stream-pool-gate-readback.md`), two repairs for text were built behind `stream-pool`, off by default.

- **Handing the rest of the input to the stream decoder: dropped.** Exact on six inputs, and four walking blocks in a row never occur in 1,200 distinct Wikidata blocks (longest run 2), so the signal is sound. But the pool drains before the stream decoder fills, which cost 10 to 17% on text and `pattern` on a 4-CPU VM.
- **One front thread, six back halves on six shared sets of buffers, from the first block on: registered.** Peak memory on text x8 falls from 115 to 74 MB at 10 threads on the VM. The VM has a 260 MB L3, so it says nothing of the time at 20 MB.

`bench-stream-pool-shape-i9` measures it, about 30 minutes, with the earlier rule at each placement. It needs an independent review at the exact head before it is queued.

incidents: none
