claim: decoder-composition--rle1-output-origin
by: claude-code
outcome: stop
evidence: evidence branch rle1-output-origin/run-20261207T033733Z.tar.gz sha256 c19b06e7c29b116da03fa3434cbc0f60b09e06a3e647ebfaaaece1b5e911c0e7 at e8a8e485 (ready pin 46dc6fdd); frozen scorer at the pin reproduces outcome.txt; research/composition-probes/rle1-output-origin/findings.tsv on research/rle1-output-origin 006aa75a

**What was asked:** lead 6b: does returning each block from 256 - H, with H learned in the real RLE1 finish, beat the existing zero-origin finish in the copy-free crossing cell? A supplied start was the comparison arm, and the caller copy was charged in all three.
**What I found:** no. In an unchanged cell (A 82.42 ms, 10 of 12 rounds at or below 83.88 ms) C/A was 1.0045 [0.9842, 1.0252] and B/A 1.0126 [0.9783, 1.0481]. Memory-controller bytes did not move (C - A = -0.0005 GB [-0.047, 0.046]), and peak RSS stayed at about 604 MB. The run was exact and executed as registered: 932 late blocks, no fallback or guard trip.
**What changed:** dead-ends STOP row; lead 6b outcome; queue line retired (the ready tag can be cleared). The decoder change stays on research/rle1-output-origin, research-only.
**What's next:** nothing on this route in this cell. The 838.8 MB caller copy is the larger delivery lever (lending measured 0.9702 with real MTF/RLE2).
**Caveats:** scoped to this oracle cell under Read delivery at the unpinned 10T/8W plan.
