claim: grothendieckian-synthesis--interval-cut-emitter-consumer
by: claude-code
outcome: partial
evidence: research/synthesis/interval-cut-emitter-consumer/README.md; research/synthesis/interval-cut-emitter-consumer/harness/{src/main.rs,score.py}; research/synthesis/interval-cut-emitter-consumer/data/{screen-dev.jsonl,screen-dev-score.txt,c0-diagnostic-dev.jsonl,consumer-heldout.tsv,consumer-train.tsv,env.txt}; src/ideal/construction.rs::set_substitute; registration frozen ec8f7a26, screen parameters fixed b3100261 before timing

**What was asked:** The emitter consumer test that the census earned, run on the census-chosen cut `fixed:GF:1:4` only. Feed the prebuilt residual as an Open-format table into the shipped consumer (four-lane walk, placement, mark transport, word expansion, RLE1, CRC; no free offsets) and compare it with Open's own prebuilt table.
**What I found:**
- The residual tables are **byte-exact through the unchanged consumer**: 232 of 233 Open-route blocks substituted, the reference output SHA-256 reproduced, all replays on `lanes::walk` with 0 fallbacks, and the mark transported by one split edge when the primary lies outside the cut.
- Paper estimate (structural, held-out): 3,782,581 edges instead of 13,525,480. Codes rise from 223,367 to 1,550,326. `lanes::fits` admits all 116 blocks.
- Development screen, frozen rule, 9 AB/BA pairs on 4 vCPUs at 8 threads: **BUDGET g**. B was faster in 7 of 9 pairs (the bare threshold), with g = **12.35 ms summed worker walk, 53 µs per block**, about 8% of the walk. Edge count barely matters; word expansion and placement dominate the walk.
- Diagnostic: Open's own construction is C0 ≈ 1.12 ms per block on the same host. The strip-path builder (about 76.5k visits per block) plus Open's construction on D (about 32.6k rows per block) must fit in C0 + g ≈ 1.17 ms. At Open's own per-edge construction rate that comes to about 1.04 ms, which is break-even. At #2597's unoptimised probe rate it does not fit.
**What changed:** A research-only `construction::set_substitute` hook, compiled under `ideal-construction` only (Record stores a substitute table, and Replay feeds it to the unchanged walk); a harness and scorer; the record; and the idea claim `interval-cut-residual-builder`.
**What's next:** (1) An i9 replication of this screen on the 10T unpinned cell, registered as a cooperative `mechanism` recipe, because 7 of 9 on an oversubscribed host is the bare threshold. (2) Only if (1) holds, price a builder exploiting the paths' independence plus Open's construction on D against C0 + g on the same cell.
**Caveats:** Development host only (8 threads on 4 vCPUs); not a decoder claim. The C0 figure is a diagnostic outside the frozen rule. The registration's host description was corrected after the screen (Intel Xeon, not AMD EPYC); nothing else changed.
**Sensed:** none
**Incidents:** none
**Utility:** 3 | First consumer-faithful price for the interval form. The residual table is byte-exact through the shipped walk. The emission saving is real but small (53 µs per block), which turns the route into one sharp question: can independent strip paths be visited no slower than Open constructs an edge?
