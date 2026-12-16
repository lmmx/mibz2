claim: decoder-composition--direct-spell-fused-clmul-settlement
by: claude-release
outcome: done
evidence: [i9 bundle](https://github.com/lmmx/mibz2/tree/evidence/release-scaling), attempt `bench-release-decode-parallel-x4/20261216T213115Z-aef9da47f400`
verdict: positive

Integrated production comparison of the #3491 port against released 0.5.31 on the shipped whole-output `decode_parallel`, recipe `bench-release-decode-parallel-x4`, ready pin `aef9da47f400`, bundle `decode-parallel-20261216T213122Z` sha256 `02d156d1…` (verified against its sidecar), exit 0. The candidate is master commit `631ac4bf1da8` (#3577), built by the recipe from that exact commit; the console log names it against `v0.5.31` (`020a96d3`). All 96 samples succeeded and every Wikidata ×4 output carries the same hash. `dispatch.txt` records both sides on the direct route in every cell, so this isolates the port, not the placement route. Complete public `decode_parallel` call: allocation, decode, assembly and CRC; the contiguous vector is returned alive; unrestricted (no pin, no held spinner), 12 paired rounds.

| candidate / 0.5.31 | API | wall | CPU | peak RSS |
|---|---|---|---|---|
| Wikidata ×4, 10 threads | **0.9363 [0.9246, 0.9481]**, 170.8→160.7 ms, **5.22 GB/s** | 0.9595 [0.9483, 0.9708], 277.7→268.9 ms | 0.9383 [0.9293, 0.9475] | 0.9984 |
| Wikidata ×4, 20 threads | 0.9454 [0.9291, 0.9620], 5.24 GB/s | 0.9607 [0.9482, 0.9734] | 0.9448 | 0.9998 |
| Wikidata ×1, 10 threads | 0.9692 [0.9505, 0.9883] | 0.9800 [0.9632, 0.9971] | 0.9632 | 1.008 |
| Wikidata ×1, 20 threads | 0.9227 | 0.9521 | 0.9234 | 0.988 |

This reproduces the screen on the shipped build (fused/stock 0.9307 API, 0.956 wall) with the probe selector removed: the port is a 6.4% API and 4.1% wall reduction at ×4 on 10 unrestricted threads, with 6% less CPU and unchanged memory, and the first shipped whole-output API above 5 GB/s on the call (5.22 GB/s). Complete wall is 268.9 ms, 3.12 GB/s.

Against the released baseline of 0.5.31 over 0.5.30 (API 0.926–0.936) the two compose: 0.5.30 pool 183–184 ms → 0.5.31 direct 170.8 ms → port 160.7 ms, 12.5% in total on the call.

Disposition: qualified. The port is on master and is the 0.5.32 candidate; the release proceeds under RELEASING (recalibration, pre-publication gate, publication). The read-back row is dequeued with this delta.

incidents: none
