claim: decoder-composition--idle-smt-finish
by: claude-code
outcome: partial
evidence: research/composition-probes/idle-smt-finish/README.md, PREDICTIONS.md, EVICTION-AUDIT.md, SMT-RECONCILIATION.md

**What was asked:** review the multicore swarm's six preserved branches, join the viable candidates without repeating overlapping lifecycle changes, treat finishing on idle second CPUs as its own high-thread-count question, and audit the cache-eviction candidate.
**What I found:** four branches change the same few functions of the direct route, so they became one lifecycle arm. Two propose the same 16 KiB emit tile, so that is one arm too. The swarm's candidate for the idle second CPUs had never been run and hangs on Wikidata: a finisher asleep at the last block is never woken. Its rewrite does not. Five later branches audited the same candidate. Of what they report, the rewrite still had one fault, more buffers in use than its limit when finishers come late, and shared one harmless trait with the shipped decoder. Both `clflushopt` candidates repeat the mechanism #3936 stopped, and leave its measured flush price out of their forecasts.
**What changed:** two i9 runs are registered and neither is queued: `bench-direct-lifecycle-i9` (a 2 x 2 at ten threads) and `bench-idle-smt-finish-i9` (8 or 10 finishers at twenty threads, pinned and not, with affinity and contention controls; never a ten-worker result). The pool now limits buffers by what is finished, and by bytes. One small comparison replaces the five that the branches proposed. Every STOP stands. The early-placement drafts that can pass a wrong block CRC stay on hold.
**What's next:** on 27 December Louis approved the ten-worker run only, once #4111 had merged. It is registered again on that master (`d7c4a073`) and needs a fresh review, then runs once in its turn. The twenty-thread run stays unqueued: its forecast lies below its own bar. Its memory figures (1.41 GB read) neither close the eviction question by traffic nor price it; the STOP stands, and the i9's cost of a refetched line and of a flush would decide it.
**Caveats:** no figure here is a time on the i9. The container has no sibling CPUs, so the pinned arms were tested on pretended pairs.
**Sensed:** #3936's dead-end row never reached master, which is how two branches came to propose the same thing again.
**Incidents:** none
