claim: decoder-composition--stream-source-pool
by: claude-code
outcome: partial
evidence: origin/evidence ad89b75d (sha256 382965fa); research/composition-probes/stream-source-pool/gate/README.md; src/pooled/gate.rs (feature stream-pool, off by default)

**What was asked:** harvest #3923: say why its text and `pattern` guards fail on the i9, and repair that before proposing any default.
**What I found:** the pool itself is not slower there; ten back halves at once are. From 6 pinned to 10 unrestricted threads the pool's CPU on the same text goes from 300 to 660 ms (`pattern` 400 to 910) and the call gets slower. This is November's fallback-walk cliff (`fallback-walk-footprint`): flat at six workers, 1.34 times the CPU at eight on ten cores. The stream decoder has run six workers there since 0.5.35; the pool ran ten.
**What changed:** a cap on how many threads run a block's back half, only while recent large blocks are refused by the open kernel. Symbols are still read on every thread. No block of Wikidata x4, distinct or zeros is ever held, even at a cap of 2. All 768 functions of the default build have master's machine code. Registered `bench-stream-pool-gate-i9`: caps 6, 5, 7, and the placements the first run left open (20 threads, 4 with a spare worker, guards at 8 and at 10 pinned), with a per-placement ADMIT rule. Before any data, a second participant corrected the scorer to refuse, at 6 pinned threads too, a cap that held a primary's block, as the frozen rule says.
**What's next:** independent exact-head review, the queue row under `stream-pool-gate-i9-queue`, the run. ADMIT hands on the dispatch change to `BzReader::parallel`.
**Caveats:** no i9 data for the cap yet. Where there is no cliff the cap costs time: on a 4-CPU VM, 3 of 4 threads, text 1.135 [1.094, 1.178], random 1.120 [1.075, 1.168]. So it belongs at measured placements only. The shipped in-memory pool runs ten uncapped too; the run times it with and without the cap.
**Incidents:** none
**Utility:** 3 | 22 to 25% of a file reader's time on Wikidata at 10 threads, if the guards hold.
