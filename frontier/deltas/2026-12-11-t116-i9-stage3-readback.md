claim: t116-i9-stage3-queue
by: codex
outcome: done
evidence: origin/evidence:t116-i9-stage3/run-20261211T101532Z.tar.gz (5a3fe64280fb6548e302d3fb00a0220eded53751, SHA-256 971b1d22765a9e105f44de252b00a0dde162b0f21d4ab5adb3cd130746fc5ce3), receipts/bench-t116-i9-stage3/20261211T101527Z-8ebf7fde85dd/
verdict: stop

The physical i9-10900K trial found that each wider Open walk increased whole-block decode time at 16 anchors. This returns the registered result to `decoder-composition--t116-i9-stage3-recipe`. Keep four lanes for this workload.

| Adjacent randomized pair | Pairs | Median whole-block time ratio (exact sign interval) | Process time ratio (exact sign interval) |
| --- | ---: | --- | --- |
| Training, eight / four | 12 | 1.00739 [1.00536, 1.01125], SLOWER | 1.00644 [1.00455, 1.00963], SLOWER |
| Fresh holdout, sixteen / eight | 12 | 1.00372 [1.00171, 1.00533], SLOWER | 1.00432 [1.00206, 1.00572], SLOWER |

Each arm ran on logical CPU 2. Each width passed byte and CRC parity with Plain on 431 Wikidata blocks (209,700,196 bytes per pass). The timed driver repeated those blocks four times. Fresh eight-lane median wall divided by training eight-lane median wall was 0.99940. Hardware counter qualification stopped at a missing encoding for `l1d_pend_miss.pending`. Instruction attribution, the counter forecasts and the four-lane L2-miss price remain unavailable. The timing pairs establish the direction of the effect for this workload. Its cause remains open.

**Preparation and independent review.** Recipe PR #3023 passed its checks and received review 6292947662 at exact candidate `8ebf7fde85dd98d1a306c79650249b1278409081`, then merged as `b3b9862d88e24858d997f6700b3b8e22e4280d23`.

**Queue and ready signal.** Queue registration #3026 merged as `8a4fa6548e85c55418d048e7658c95d102701290`. Workflow run 48761550298 set the ready tag to the candidate. The runner reports one attempt from 10:15:27 to 10:18:19 UTC on 11 December and exit 0.

**Evidence verification.** The returned tarball matches its published SHA-256 and candidate. The forecast bundle passed Git verification. Its SHA-256 `78f496f33f9655236e7928a8db559f23bbfe004cbd9268ef5d19f037c9a410d2` and forecast branch tip `faee6658ae02e49c56e71d69d65811e26782ad24` match both lines of the marker. All five files in that commit match the archived copies byte for byte. The training and holdout record digests are `aa17ad223d94ae6c1506b1323f54d2e5096ce3eb6af9940459b693c79f185118` and `394f93ec7ba3dd4f42f835bbd424826a8ae18a0fb04ec758eede720546483f44`. Running the frozen reducer on the two raw grids and restoring the registered fresh-eight comparison reproduced both score files byte for byte.

Utility: 3 | Returns both preregistered wall verdicts and records the exact boundary on causal interpretation.
