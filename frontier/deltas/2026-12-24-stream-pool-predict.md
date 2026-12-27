claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: partial
evidence: PR #3923; research/composition-probes/stream-source-pool/predict/README.md

# The first block's header says which reader a stream suits

After NONE from `bench-stream-pool-gate-i9` (`2026-12-24-stream-pool-gate-readback.md`), the question was whether text and `pattern` can be kept off the pool before they cost anything.

- **They can.** The 15-bit selector count, set against the level's block size, calls the route of 1,835 of 1,861 large blocks right, over 20 files. It separates every i9 input. It predicts speed, not output: either reader decodes any stream.
- **Built, off by default:** `src/pooled/predict.rs` reads the first 4 KiB, then starts the pool or `BzReader::parallel`. Output equals production's on 23 files. The first form looked at one block and sent Wikidata itself the wrong way, because the dump begins with a 13-byte block.
- **Withdrawn unrun:** `bench-stream-pool-shape-i9`, which held the pool to the stream decoder's shape while blocks walk. It learnt a block's route only after paying for it.
- **Dropped earlier:** handing the rest of an input to the stream decoder mid-way; the pool drains before it fills, which cost 10 to 17% on text and `pattern` on a 4-CPU VM.

`bench-stream-pool-predict-i9` measures the choice, about 35 minutes, with the earlier rule at each placement. It needs an independent review at the exact head before it is queued.

incidents: none
