claim: decoder-composition--pool-worker-live-set
by: claude-code
outcome: done
evidence: research/composition-probes/pool-worker-live-set/ (findings.tsv, raw/callgrind-20mb.tar.gz sha256 44dff603...); src/pooled.rs live_set_probe; examples/pool_live_set.rs

**What was asked:** lead 0 without the workstation: which buffers a whole-block pool worker keeps live per block, and what bound in ms of the 16 stopping their retention could recover.
**What I found:** in a callgrind cache model at the i9's L3 geometry (20 MB, 20-way, write-back), nine workers' buffers sharing one cache, production per-block calls, Wikidata byte-exact: the pool order (a worker reads its own symbols, then decodes) moves 0.17 to 0.43 GB per x4 decode *less* than the stream order, at equal instructions. All Huffman-side traffic is at most 0.17 GB, 10.6% of the pool's measured +1.61 GB. Bound for giving back or shrinking the symbol storage before the Open walk: at most about 1.8 ms of the 16, and only if wall tracks traffic. The model's dominant term is finished blocks held for in-order delivery: 0.20 GB at hold 0, 0.36 at 5, 1.04 at 10, 2.83 at 18 per x4 decode. It reproduces the i9's eight-against-nine traffic difference (-0.41 to -0.60 GB against measured -0.50 [-0.62, -0.38]).
**What changed:** new record research/composition-probes/pool-worker-live-set/; a research-only probe behind `pooled-division`. No production path, queue entry or i9 run.
**What's next:** lead 0a's receipt tests the frozen prediction in README.md: at nine workers, DRAM rises with mean held blocks, steepest from 5 to 18; refuted if moving mean held by 5 or more there changes DRAM by under 0.3 GB. If it holds, the operation to price is holding decoded output across the delivery wait (direct placement or eager delivery are candidates that must earn offsets and lending), not the symbol buffer.
**Caveats:** a model, not a measurement: one simulated cache, no private L2 or prefetchers, round-robin rather than concurrent; production OpenCells, not the i9 cell's supplied stores. Bytes only: pool8 moved 0.5 GB with no wall change, so no ms is claimed beyond stated ceilings.
**Incidents:** none
**Utility:** 2 | closes the symbol-buffer line as the main lever before anyone builds it, and leaves a calibrated, falsifiable traffic prediction for the diagnosis receipt.
