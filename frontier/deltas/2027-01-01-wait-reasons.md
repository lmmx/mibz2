claim: wait-reasons
by: claude-code
outcome: done
evidence: `evidence` branch at 33cfac5431b, wait-reasons/run-20270101T185800Z.tar.gz (sha256 b11734551a450c22af42135480a79a943b6ab3850fddacc89b9df6a6c350c5af), run bench-wait-reasons-i9 at 6c982b7ae1cc56f1812a077456778a61cb184c85; PRs #4257 and #4261; reviews 6584899416 (not fit) and 6584992317 (fit)

**What was asked:** #4243's candidate does 11% less work at ten threads and finished no sooner. What do its idle threads wait for?

**What I found:** the calling thread, which is busy with the benchmark's own hash. On x4 94% [92, 96] of the added idle time is workers stopped at the window with the next block finished and not taken. The caller hashes for 96 of 105 ms.

With nothing reading the bytes the candidate is faster at ten threads: 0.915 [0.900, 0.933] on x4 (87.9 ms, 9.5 GB/s) and 0.908 [0.900, 0.916] on c05. Those cells were planned and reported, and not judged.

Raising the limits fourfold does not help. It makes hashed x4 14 to 19 ms slower, because the hash slows.

**What changed:** the result is in `research/explorations/wait-reasons/`, and the queue row is retired. No limit changes, and #4243's LOSS stands.

**What's next:** the in-memory thread registers a successor to #4243, timed with a caller that reads every byte and one that does not. Any ten-thread in-memory figure near 9 GB/s should be read knowing that the hash is inside it.

**Caveats:** the recording's cost is not shown to be within 2% on 0.5.42. Wikidata only, so nothing here explains the files that lost in #4243. That the hash slows because blocks leave the cache is a guess.

**Incidents:** none
