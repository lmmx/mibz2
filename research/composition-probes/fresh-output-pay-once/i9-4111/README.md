# What the strip-constructor run says about this campaign's prices

`bench-strip-constructor-lb64-i9`, attempt `20261226T225926Z-e332590763d5` on `origin/evidence`, ended 26 December 23:34 UTC, complete.
Read here only to calibrate. The run belongs to #4111, whose owner reads it back. Nothing was posted there.

`score.json` is the output of that branch's own `i9/score.py`. `cells.txt` has means of its raw samples. Batch digests matched.

| x4, ten workers | i9 | counts had forecast | this VM, **one** worker (not evidence) |
|---|--:|--:|--:|
| H81 / stock | 0.9918 [0.9884, 0.9951] PASS | 0.979 | 0.984 |
| b2v9 / stock | 0.9924 [0.9894, 0.9955] PASS | 0.977 | 0.974 |
| LB64 / b2v9 | **1.0411 [1.0369, 1.0452]** STOP | 0.990 | 1.003 |

#4111 merged with H81 on 27 December (`d7c4a073`). The rule takes H81, on a lead over b2v9 that is not resolved (1.0007 [0.9972, 1.0041]).

## What changes here

1. **Core work is worth about a third of its counted price.** b2v9 realised 0.33 of it and H81 0.37. An instruction is worth at most
   0.26 cycles (0.37 at the top of the interval). Forecasts that bank instructions one for one are too high.
2. **LB64's loss is a footprint cost, in processor time and not in waiting.** It spent 47 ms more CPU a call on x4 and 17 on x1. A fit of the two is
   about 6 ms a call (2.8 to 9.4) and 44 us a block. On h06, where most blocks decline LB64, the fixed part is most of the loss. Peak memory rose 9.4, 9.4 and 3 MB
   on x4, x1 and h06.
3. **The replay cannot price it.** It has LB64 at about 1,100 more memory lines and 1,000 to 1,400 more L3 lines a block, some 8 us at its own latencies. At a
   uniform price that paid for 44 us, stock's own lines would cost more than the i9 spends. So line prices are not raised, and the shortfall is left as an error
   term outside the counts. It widens every forecast here.
4. **No single cause is established.** Refuted or negligible: system calls, locks, false sharing, the order of stages, gathers, buffers cleared or allocated a
   block. Likely parts: memory growth paid once a call (0.95), savings that no thread realises (0.85), more lines through a 256 KiB L2 (0.75).
5. **Spread.** Paired differences on x4 have a standard deviation of 3.3 ms in one layout, 2.3 with both averaged: 128 rounds give about +-0.6 and +-0.4 ms.
   #4104's was 1.6. Plan for the larger.

**One cheap reading would settle point 4:** six interleaved pairs of the existing LB64 and b2v9 binaries, cycles, instructions, task-clock and memory-stall cycles in
one counter group. It is for whoever owns LB64.

The three independent checks behind this page are in `../waves/calibration-checks.json`.
