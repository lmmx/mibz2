claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: partial
evidence: `evidence` branch, stream-pool-predict-i9/run-20261225T001810Z.tar.gz (sha256 4d6ae09a2557ec5dda0c3dafdd5e30195e141a9ffd7a4f6897c973ee9fa80485); PR #3923 at 5b0a6b66; review 6498730954

# Choosing the streaming reader from the first header: ADMIT at 8, 10 and 20 threads

`bench-stream-pool-predict-i9` ran at the reviewed head, 00:18 to 00:42 UTC. The digest matches, and the frozen scorer rerun offline gives the same report: `ADMIT all_10,all_8,all_20`. **A file of Wikidata followed by text is 15.5% slower**; that input was reported, not judged.

Wall over `BzReader::parallel` on the same file, 12 paired rounds, default build:

| input | 8 threads | 10 | 20 |
|---|---|---|---|
| Wikidata x4 | 0.803 [0.791, 0.816] | 0.797 [0.742, 0.855] | 0.742 [0.719, 0.765] |
| 1,200 distinct blocks | 0.772 [0.754, 0.791] | 0.771 [0.758, 0.784] | 0.749 [0.733, 0.766] |
| Wikidata x1 (not judged) | 0.897 [0.886, 0.909] | 0.860 [0.812, 0.912] | 0.866 [0.833, 0.899] |
| text x8 | 1.006 [0.977, 1.037] | 1.001 [0.971, 1.031] | 1.009 [0.971, 1.048] |
| `mixed` (not judged) | | **1.155 [1.134, 1.175]** | |

`pattern`, random and zeros are within 1.5% of level everywhere; every decode went to the registered reader and none of the pool's blocks was repaired. Peak memory on distinct blocks rises by up to 36 MiB at 10 threads; CPU on Wikidata x4 by 17 to 25% at 10 and 20, and not at 8.

**10 pinned is not admitted.** Wikidata x4 is 0.871 [0.719, 1.054] there. Two of its 12 rounds took 249 and 243 ms where the others took 104 to 130.

**Those slow rounds are the pool's, and unexplained.** Counting decodes over 1.3 times their cell's median in this run and the last: 5 of the pool's 1,068 (4 of 252 pinned, 1 of 816 unrestricted) and none of the stream decoder's 972. Wall and CPU both roughly double, so the threads were running, not waiting. The excess is much the same whatever the input: 110 to 130 ms of wall and 1.1 to 1.3 s of CPU, on decodes of 114 to 202 ms. That looks like one event of fixed length, not work that grows with the input. No counter was read, so the cause is not known. It has to be found, or shown to be harmless, before the pool becomes a default.

**Missed predictions:** `mixed` 0.92 (0.84 to 1.05), measured 1.155. The pool saves about 5 ms on the Wikidata part and loses about 20 on the text part. Everything else at 10 unrestricted, 8 and 20 fell inside its range.

**Correction to the registration's README** (review 6498690312): the first run had also timed the uncapped pool on the primaries at 10, 6 and 4 pinned and at 8 and 4 unrestricted. Of the placements judged here only 20 was new to it.

**What ADMIT allows:** registering the change to `BzReader::parallel`'s dispatch at 8, 10 and 20 unrestricted threads on the release-scaling contract, not the change itself. Before that: the slow rounds, a source that returns 0 and later has more, one that panics in the first 4 KiB, a slow pipe held up by the look-ahead, and the counts between 8 and 20 that were not measured.

incidents: none
