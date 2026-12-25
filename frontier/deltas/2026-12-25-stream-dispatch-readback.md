claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: partial
evidence: `evidence` branch, stream-dispatch-i9/run-20261225T110545Z.tar.gz (sha256 12ec2e841eb5d8efd25f4471843cd96175c03e0f1bc39f95031371f0741ba5d3); PR #3923 at 30e6b3e3; review 6506683638

# The whole-block pool as `BzReader::parallel`'s dispatch: REJECT, on text at 8 and 16 threads

`bench-stream-dispatch-i9` ran at the reviewed head, 11:05 to 12:23 UTC, between two batches of #4025's re-run and not beside either. The digest matches, and the frozen scorer and the contract's judge, both rerun offline, agree with the run: contract `VALID PASS`, cells `REJECT pinned=8,10`. **#3923 does not merge at this head, and `BzReader::parallel` stays as it is.**

Wall over the stream decoder, 12 paired rounds, default build, all 20 CPUs allowed:

| input | 8 threads | 10 | 12 | 16 | 20 |
|---|---|---|---|---|---|
| Wikidata x1 | 0.780 [0.758, 0.802] | 0.793 [0.776, 0.809] | 0.791 [0.757, 0.827] | 0.735 [0.705, 0.767] | 0.754 [0.721, 0.788] |
| Wikidata x4 | 0.779 [0.774, 0.783] | 0.759 [0.735, 0.784] | 0.776 [0.758, 0.795] | 0.736 [0.713, 0.760] | 0.738 [0.720, 0.757] |
| 1,200 distinct blocks | 0.773 [0.767, 0.779] | 0.743 [0.737, 0.750] | 0.744 [0.730, 0.758] | 0.731 [0.717, 0.745] | 0.736 [0.727, 0.745] |
| `mixed` | 0.907 [0.876, 0.940] | 0.940 [0.921, 0.961] | 0.896 [0.873, 0.920] | 0.901 [0.871, 0.932] | 0.902 [0.859, 0.946] |
| text x8 | **1.102 [1.040, 1.168]** | 1.014 [0.995, 1.033] | 1.002 [0.958, 1.047] | **1.097 [1.043, 1.153]** | 1.049 [0.993, 1.108] |

The rule allows no guard above 1.05. `pattern`, random and zeros are within 1% of level; the second build at 10 threads agrees throughout.

**Pinned to one CPU a core**, where the change does nothing and the pool was timed by name, both counts pass: at 8, x1 0.863 [0.835, 0.892], x4 0.833, distinct 0.807; at 10, x1 **0.759 [0.744, 0.774]**, x4 0.708, distinct 0.757. Text is 0.995 and 0.999 there. This is the release-scaling placement up to 10 threads.

**The contract** has Wikidata x1 at 0.900 [0.873, 0.928], 0.880 [0.850, 0.912] and 0.898 [0.888, 0.909] at 12, 16 and 20 threads, and level at 1 to 10, where the change does not act. Its one text file loses 2.9% at 12, accepted by policy. Release scaling would have been unchanged at 1 to 10 threads.

**Text runs the same instructions in more cycles.** Every text decode, in either arm, takes 1.94 to 1.97 thousand million instructions, and either 1.3 to 1.7 thousand million cycles or about 2.0 to 2.6. Default-build decodes above 1.9, of 12: the new reader 10, 0, 0, 8 and 8 at 8, 10, 12, 16 and 20 threads, the stream decoder 1, 0, 1, 1 and 4; pinned, none of either arm's 24. Two threads sharing a core would give that, so the likely cause is where the scheduler puts the workers. That was not observed: no record says which CPU a thread ran on.
Both readers start the same number of threads on text (counted with `strace`), but the new one's feeder is started, and reading, before the workers exist. The form admitted on 25 December (`stream-pool-predict-readback`) chose by the first header, then built the ordinary stream decoder with no feeder, and text was level there at 8 and 20 (1.006, 1.009). So the hand-over is suspected, not the prediction. That compares two runs; it is not a test.

**Slow decodes.** None in the 444 that used the pool. The one listed is the stream decoder's (`pattern`, 8 pinned: 96 ms against 70, the same instructions in 1.4 times the cycles). The earlier five stay unexplained.

**Predictions.** Missed, all on the fast side: x1 at all five unrestricted counts, and x4 pinned at 10 (0.708 against 0.80 to 0.87). Text was predicted level at 10 and is; its losses at 8 and 16 were not foreseen. Inside: `mixed` at 10, and the contract's Wikidata at every count. Peak memory on distinct blocks rises by up to 32 MiB unrestricted and 36 pinned, and CPU on x1 by 10 to 19% from 10 threads up. `pattern` was not timed at 12 or 16.

**What it leaves.** Text left wholly to today's reader would be a different build, with its own registration. The pinned result justifies registering the pool on that placement, which the contract would then judge at 8 and 10; it changes nothing by itself. No gain here may be added to another candidate's.

incidents: none
