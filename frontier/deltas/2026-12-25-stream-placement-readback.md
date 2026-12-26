claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: partial
evidence: `evidence` branch, stream-placement-i9/run-20261225T211418Z.tar.gz (sha256 ec0887f7ce738461ec5497395d79ef90c548b11901b227bff1f6c1bbb20109e4); PR #3923 at fe666e4b; review 6510169772

# The whole-block pool with text given back: PARTIAL all, and the contract fails on one text file

`bench-stream-placement-i9` ran at the reviewed head, 21:14 to 22:47 UTC. The digest matches, and the frozen scorer and the contract's judge, both rerun offline, agree with the run: cells `PARTIAL all`, contract `VALID FAIL`. **#3923 does not merge at this head, and `BzReader::parallel` stays as it is.**

Wall over the stream decoder on shared cores, default build, 12 paired rounds (text 48). Every count passes:

| input | 8 threads | 10 | 12 | 16 | 20 |
|---|---|---|---|---|---|
| Wikidata x1 | 0.799 [0.782, 0.817] | 0.820 [0.797, 0.843] | 0.833 [0.797, 0.870] | 0.772 [0.734, 0.813] | 0.813 [0.785, 0.842] |
| Wikidata x4 | 0.817 [0.811, 0.823] | 0.781 [0.746, 0.819] | 0.801 [0.777, 0.825] | 0.789 [0.765, 0.814] | 0.793 [0.771, 0.815] |
| 1,200 distinct blocks | 0.827 [0.825, 0.829] | 0.795 [0.785, 0.807] | 0.791 [0.782, 0.800] | 0.790 [0.778, 0.803] | 0.784 [0.775, 0.795] |
| `mixed` | 0.964 [0.942, 0.987] | 0.957 [0.938, 0.975] | 0.936 [0.908, 0.964] | 0.932 [0.909, 0.956] | 0.942 [0.925, 0.958] |
| text x8 | 1.005 [0.988, 1.021] | 1.008 [1.001, 1.015] | 1.020 [1.004, 1.036] | 1.028 [1.015, 1.041] | 0.994 [0.979, 1.009] |

**Pinned to one CPU a core**, 10 threads pass (x1 0.845 [0.821, 0.869]) and 8 do not: x1 is 0.938 [0.900, 0.977], over the bound of 0.95. `mixed` loses there: 1.018 [1.003, 1.033] and 1.046 [1.002, 1.092].

**The contract.** One text file, about 20 ms, takes 1.046 [1.024, 1.068] at 8 threads and 1.046 [1.027, 1.064] at 10. At 2 threads, where the change does nothing, it reads 1.086 [1.004, 1.174]. Wikidata's best is 0.878 [0.829, 0.930] at 16, too small a gain to carry that by the policy's rule. Wikidata is 0.924 at 12 and 0.912 at 20, but **level at 8 and 10** (0.977 [0.949, 1.005], 1.002 [0.953, 1.054]), the pinned placement.

**Text's loss is a fixed cost of about 0.9 ms** (0.91 [0.48, 1.34] at 8, 0.92 [0.56, 1.28] at 10). Text x8 is eight times as long and hides it. After the run it was reproduced on a 4-CPU VM, one text file at 10 threads, 500 paired rounds, medians:

| build | over today's reader |
|---|---|
| this head | +1.04 ms [+0.52, +1.52] |
| reads 4 KiB, not 1 MiB, before deciding | +0.96 ms [+0.51, +1.56] |
| that, and the stream decoder's threads started before the verdict | +0.11 ms [-0.44, +0.66] |

So the cost is the late start of the stream decoder's threads, not the first read. Starting them early showed no cost on Wikidata x1 there: -8.6 ms [-11.6, -6.6] against this head's -7.3 [-9.4, -5.4], 170 rounds. That is a VM result on a diagnostic build, not reviewed.

**Core sharing is not why some text decodes are slow.** The last readback suspected it. Decodes above 1.9 thousand million cycles had their cores to themselves for 0.997 of the time, the rest 0.998. They now come equally in both readers: nearly all at 8, 16 and 20 threads, two in three at 12, none at 10 or pinned. The cause is unknown.

**Predictions.** Missed: distinct at 8 (0.827 against 0.77 to 0.81), the contract's Wikidata at 10 (1.002 against 0.83 to 0.94) and its text, and the sharing explanation. Inside: x1, x4, text x8 and `mixed` on shared cores, and x1 pinned. No decode of 1,680 was 20 ms and 15% over its median.

**What it leaves.** By the frozen outcome the change is cut to shared cores, as a new head with its own review and contract run. Cut alone, it would still carry the 0.9 ms on text at 12, 16 and 20. Whether a further run is made is Louis's decision.

incidents: none
