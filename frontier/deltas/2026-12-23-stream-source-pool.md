claim: decoder-composition--stream-source-pool
by: claude-code
outcome: partial
evidence: research/composition-probes/stream-source-pool/ (README.md, results/vm-t4.tsv, vm-r1-t4.tsv, vm-r1-t2.tsv), src/pooled/stream_pool.rs (feature stream-pool, off by default), rule frozen at 69a75198

**What was asked:** rethink the decoder's parallel schedule: what must be serial, and what only is today?
**What I found:** for a file or pipe, the serial Huffman scanner is a choice. The format needs only the block chain and the stream CRC in order. A pool that guesses block starts from their magics, with the caller checking the chain and decoding any missed block itself, takes 0.892 [0.860, 0.925] of `BzReader::parallel`'s time on Wikidata x4 and 0.888 [0.844, 0.935] on 525 distinct blocks (VM, 4 threads, reads, thread starts, scan and CRC included), with 0.556 and 0.829 of its peak memory. No guard is slower at 4 threads; random is 1.154 at 2. The first run's random memory (1.275) was repaired to 1.051. The pool leaves 2.6 to 3.1% of the CPUs idle on Wikidata, so splitting blocks or stealing stages has at most that to win on many-block input.
**What changed:** the pool behind a feature, two `Scanner` methods under the same feature, a CI test step, and the recipe `bench-stream-source-pool-i9` with its rule and predictions. The default build's code is unchanged.
**What's next:** independent review of the registration, then the queue row (`bench/workstation-queue.txt` is held by contended-first-touch-queue) and the i9 run. KEEP there justifies an adoption claim for `BzReader::parallel`'s dispatch.
**Caveats:** VM times only. The i9 forecast (0.76) comes from the 0.5.35 in-memory reader, not from this code. V8 of decoder-composition-capability (2 December) had the idea first and measured 0.740 on a 2-CPU VM.
**Incidents:** none
**Utility:** 2 | the general reader can drop its serial stage; the size of the gain on the i9 is not known yet.
