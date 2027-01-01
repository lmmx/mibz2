claim: busy-neighbours
by: claude-code
outcome: done
evidence: `evidence` branch at 4c79785997e, busy-neighbours/run-20270101T212230Z.tar.gz (sha256 bc922acc7e84946df58dda89dc2ab30887430521df64cfe1ce00d146ce0dcdfd), run bench-busy-neighbours-i9 at 90b2a62483351c408de8de4c3b2106074604db61; PRs #4265 and #4266; review comments 8289865888 (not fit) and 8290195820 (fit)

**What was asked:** the in-memory pool's work gets dearer on more cores. Is that the machine, or the large pool?

**What I found:** NEIGHBOURS, on both files. The pool on five cores takes 13.9% (x4) and 18.9% (c04) more processor time beside a separate decode on the other five. On ten cores it takes 16.2% and 21.9% more, so the neighbour gives 85% [83, 88] and 86% [84, 88] of the rise.

Beside five cores that only spin it takes no more (+0.1% and -0.8%). So the cost is in the shared cache or memory, and not in the number of busy cores.

What is left for the pool's own design is about 2 ms of wall at most on either file. The whole rise is about 14 ms of x4's 103.

**What changed:** the result is in `research/explorations/busy-neighbours/`, the performance model page says it, and the queue row is retired. Nothing in production.

**What's next:** tell lost cache space from memory traffic, with neighbours that load one and not the other. Until then, prefer changes that touch less memory in wiring and spelling to changes in the pool's scheduling.

**Caveats:** one machine, one release, Wikidata only. Two small pools have two callers and two windows where the large one has one of each. The walls are ceilings that assume the time is shared evenly.

**Incidents:** none
