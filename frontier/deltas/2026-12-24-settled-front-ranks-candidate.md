claim: decoder-composition--settled-front-ranks
by: claude-code
outcome: partial
evidence: research/composition-probes/settled-front-ranks/adopt/README.md; source #3940 at 3e28f5db; VM only

**What was asked:** carry #3994's front to the public streaming reader at few threads, on the release-scaling contract, with its gain kept apart from #3923's.
**What I found:** in production form it takes about 4 to 5% off Wikidata x1 on a noisy 4-CPU VM at one thread (0.949 [0.911, 0.990]) and with two Open workers (0.955 [0.916, 0.996]), 12 to 19% off the same data in 100 and 200 kB blocks, and at first added 3 to 5% to `runs`, whose short last block was read whole and then refused. That block is now declined from its bitmaps, and `runs` reads level. Peak memory grows by about 1 MB a worker.
**What it does not reach:** at 2 and 3 threads it needs #4028, which gives the reader the Open kernel there. From 8 threads the serial scanner is the longest station. #3923's pool shares the worker code, so the two compose there; that is to be measured, not multiplied.
**What changed:** `settled-ranks`, off by default, no new `unsafe`, stacked on #3940; and `bench-settled-front-ranks-adopt-i9`, its acceptance run, which replaces #3994's exploratory one.
**What's next:** independent exact-head review, the i9 run behind the 0.5.36 History runs, #3940, #3923 and #3992, then the default once #3940 has merged.
**Caveats:** no i9 figure yet. #3940's own gain halved between a VM and the i9.
**Incidents:** none
**Utility:** 3 | the low-thread half of the streaming reader's work, ready to be judged on the contract users see.
