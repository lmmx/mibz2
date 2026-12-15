claim: tour-release-queue
by: codex
outcome: done
evidence: origin/evidence:tour-release/run-20261212T160144Z.tar.gz (240ee0d85d84517199fa0687b6573dbf6630fa7c, SHA-256 d9db3244b66931835b03069e240dab565d3945310d3ba8fb3fb31b738de63ca5), receipts/bench-tour-release/20261212T160140Z-392771e38d84/
verdict: Mismatch reproduced. Material interaction with supplied symbols. Only the earlier-release flag fires. Original eight-worker STOP unchanged.

One attempt (#3078, #3093, #3096), 16:01:40–16:03:27 UTC. Checked start, evidence and end (exit 0), size, sidecar, digest, commit.txt, clean i9-10900K host and exact pin 392771e38d849b5442dd2551858b40c79065a900. The [frozen score](../../research/composition-probes/tour-release/README.md) reproduced outcome.txt byte for byte with `python3 -B research/composition-probes/tour-release/physical.py score EXTRACTED`. Pinned Wikidata ×4, 1,724 blocks, 838,800,784 bytes. Eight workers, 32 slots, same ordered reader. Retire this row. No repeat.

Twelve untraced rounds. C incumbent, T tour. L live, R valid-input supplied symbols. Medians [order positions 3,10]. Process CPU in core-ms, process high-water mark including preparation in KiB. Gaps above 83.8801 ms.

| Cell | Elapsed ms | CPU | VmHWM | Gap ms |
|---|---|---|---|---|
| LC | 157.116 [156.806,157.671] | 1335 [1330,1340] | 200932 [198620,202972] | 73.236 |
| LT | 155.648 [155.541,156.479] | 1195 [1190,1210] | 208062 [192476,210100] | 71.767 |
| RC | 143.647 [142.973,144.165] | 1170 [1160,1180] | 180476 [175004,186760] | 59.767 |
| RT | 128.570 [128.242,130.471] | 1060 [1050,1080] | 188310 [185620,191728] | 44.690 |

| Paired | CPU saved | Elapsed saved ms | Wall T/C |
|---|---|---|---|
| Live | 145 [130,150] | 1.273 [0.648,2.122] | 0.99186 [0.98654,0.99586] |
| Supplied | 115 [90,120] | 14.969 [12.676,16.369] | 0.89572 [0.88629,0.91027] |

Within-round difference in savings 14.357 [11.066,14.799] ms, log interaction −0.10700 [−0.10959,−0.08631]. Replay skips scanning and validation and changes traffic. Four separate trace rounds, traced/untraced median ratios LC 0.9976, LT 1.0007, RC 1.0027, RT 1.0099. [Event accounting, limits and mathematical questions](../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md).

Separate controller panel, net decimal GB/pass after nearby idle, all three readings in acquisition rounds. Includes unrelated activity. No saturation inference.

| LC | LT | RC | RT |
|---|---|---|---|
| 1.369 | 1.842 | 1.291 | 1.799 |
| 1.374 | 1.724 | 1.168 | 1.851 |
| 1.457 | 1.795 | 1.218 | 1.795 |

Utility: 3 | Identifies where the paid worker reduction stops advancing completion and a supply condition under which it survives.
