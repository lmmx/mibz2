claim: direct-lifecycle-repair-i9-queue
by: claude-code
outcome: done
evidence: `evidence` branch, idle-smt-finish/lifecycle-20261227T211434Z.tar.gz (sha256 875aacadadfa2a73335f98aaa22356cefa5d838e1a40e225403c5d37d950d9f2); attempt bench-direct-lifecycle-i9/20261227T211116Z-eb7434d3c758; PR #4113 at eb7434d3; review 6521489670

# One set of threads for scan and decode: faster on Wikidata x4, slower on distinct blocks. OWNER

`bench-direct-lifecycle-i9` ran once at the reviewed head, 21:11 to 22:02 UTC. The digest matches, all 1,160 timed calls and 36 verifications are present, and the frozen scorer rerun offline gives the same file. Verdict `OWNER`: Louis decides. Nothing is adopted.

`decode_parallel`, fresh output, ten unrestricted threads. Each factor is read from all four arms of a round, against master d7c4a073:

| input | rounds | `life`, one thread scope, 16 blocks ahead | `t16`, 16 KiB emit tile |
|---|--:|---|---|
| Wikidata x4 | 48 | **0.9844 [0.9807, 0.9882]** | 0.9997 [0.9955, 1.0039] |
| Wikidata x4, `jcc32` build | 48 | **0.9813 [0.9779, 0.9847]** | 0.9988 [0.9946, 1.0031] |
| Wikidata x1 | 24 | **0.950 [0.939, 0.961]** | 0.996 [0.984, 1.008] |
| 3,532 distinct blocks | 10 | **1.0157 [1.0102, 1.0213]** | 0.998 [0.994, 1.002] |
| text | 48 | 0.996 [0.983, 1.009] | 0.997 [0.983, 1.011] |
| `random` | 48 | 1.010 [0.997, 1.022] | 0.999 [0.988, 1.009] |
| `records` | 24 | 1.002 [0.987, 1.017] | 0.997 [0.983, 1.011] |
| `runs` | 24 | 1.013 [1.003, 1.023] | 0.990 [0.982, 0.998] |
| `pattern` | 16 | 0.985 [0.978, 0.992] | 0.996 [0.989, 1.003] |

Median x4 times: master 126.31 ms, `life` 124.16, `t16` 126.21, both 124.14.

**Why `OWNER`.** The distinct blocks are wholly above 1, and median peak memory on `pattern` is 1.110 of master's (169 against 152 MB) where the limit is 1.10. `runs` is also wholly above 1, but its estimate is inside the 1.015 envelope. `t16` reads `NO_GAIN` and stops.

**Predictions.** Missed: `life` on x1 (0.950, below the range 0.980 to 1.015) and on the distinct blocks (1.0157, just above it). Inside their ranges: master's median (126 ms, range 121 to 131); `life` on x4, though further from 1 than the central 0.994; `t16` on x4 (central 0.996); the interaction (0.998); 3,000 fewer minor faults; peak memory on x4 (0.987); wall time on the other guards. No peak-memory forecast was made for `pattern`.

**Where the distinct-block loss comes from, as far as this run shows.** Medians of the ten rounds: `life` uses 1% less processor time than master but leaves the ten workers idle for 250 core-ms a call against 91, and voluntary switches rise from 142 to 314. That idle time is enough to account for the loss. `life` plans at most 16 blocks ahead; master allows 40 at ten workers. The limit is therefore the likely cause. This run cannot separate it from the shared thread scope, because one patch carries both. On x4 idle time falls, from 53 to 40 core-ms.

**Precision.** One arm against master had a paired spread on x4 of 1.90% (`life`) and 1.44% (`t16`), and 1.65% and 1.77% in `jcc32`, wider than the 1.21% and 1.51% planned with. The result is well clear of it.

**What's next.** Louis's choice: repair (master's planning limit under the shared scope, and the `pattern` memory), close, or take it as it is. No repeat of this run. A repaired patch is a new candidate with its own registration and review. `life.patch` does not apply on the joined front end.

**Queue locks.** #4146 edited the queue file while `frame-pool-i9-queue` still held it; the lock was not checked before merging. No row was lost. That hold's checkout was gone, and on 27 December Louis approved releasing it if its queue edits were finished and it was still at 4b8c6a54. Both held. Only the lock was released; its row and ready tag were left as they were.

**Not decided here.** `bench-idle-smt-finish-i9`, the test at twenty threads, is not approved and not queued. Nothing above is evidence about it.

incidents: the queue file was edited without its lock (#4146), as above
