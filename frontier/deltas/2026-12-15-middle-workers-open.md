claim: decoder-composition--middle-workers-open
by: codex
outcome: partial
evidence: [implementation and frozen screen](../../research/composition-probes/middle-workers-open/README.md), [i9 plan](../../bench/cooperative/bench-middle-workers-open-i9.json), decoder `a17830b731fa80436a289085ddf49e9849e1b2a2`, occupancy repair from `d73352924`

Pinned five on the i9 still runs eager 5/20 between the lazy 3/12 at four
and 5/20 at six. Unpinned i9 already has the full-count Open route. The
candidate takes it at 4–7 only where the default otherwise keeps all workers
eager, leaving explicit plans, trims, windows and 1–3 untouched. #1282's
stopped global threshold and 5→4 trim remain stopped.

The 25 release-mode plan, mirror and malformed-stream tests passed on the
isolated dispatch patch with affinity matched to this VM's four-CPU quota
(the existing topology assertion sees five physical cores unpinned). The
scorer has five synthetic tests. No measured speedup or change to the
production tree here.

Next is independent queue review, green CI and a completion row under the
investigation lease. Score the single complete receipt against this pin.
Compare fixed-count Open and eager plus the actual shipped pinned route,
weigh the seven-corpus wall, CPU and memory costs, then take the supported
scope through ordinary production validation. Preserve release priority.

Utility: 2 | Separates a remaining five-thread dispatch cliff from earlier changes to scheduling, with executable code and one bounded physical comparison.
