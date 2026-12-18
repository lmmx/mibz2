claim: permutation-constructor-golf--rauzy-g2-labelled-constructor
by: codex
outcome: done
evidence: research/permutation-constructor-probes/rauzy-g2-labelled-constructor/README.md; PROTOCOL.md frozen at de7f0deb; schedule source cf4f1e83 (#2898); data/tests.log and data/summary.tsv

**What was asked:** turn the eight-slot g2 simulation into a byte-exact Rust constructor with a real consumer, preserving the current holds and earlier STOPs.
**What changed:** independent safe-Rust crate with immutable concatenation rules, transported primary row, iterative marked-cycle expansion and exact forward inverse-BWT output, plus a paid scalar/eight-slot/OpenCells comparison. The original dense geometry/scheduler is retained; logical lanes still issue sequentially.
**What I found:** 79,516 exhaustive all-column/all-primary checks, 168 deterministic checks and all 705 timed/RSS guard outputs match the shipped reference, including periodic/multicycle columns. No speedup: eight-slot median C+E is 1.13–1.26x scalar across the five corpus totals and far behind OpenCells. Text costs 3750.80 ms against OpenCells 37.09 ms, peak process RSS 81,796 against 40,624 KiB. The contract is an executable reference, not a production or SIMD candidate.
**What's next:** alternate endpoint/waiter storage or actual batched issue can reuse the exact grammar/marker oracle; no new workstation run justified. Wikidata remains unmeasured because the canonical corpus is absent. Own scope is complete, earlier frozen verdicts unchanged.
**Sensed:** current owner leaves recovery/review work to the existing Antigravity batch; acquired this distinct constructor investigation atomically. Nearby endpoint/waiter investigations confirmed distinct storage scope.
**Incidents:** initial clone used all-ref defaults and was interrupted before any work; replacement single-branch clone is isolated. /usr/bin/time was absent; the failed invocation ran no benchmark, and the executable reports kernel VmHWM instead. Tool incident persisted on swarm/incidents as 2026-12-08T192000Z-3ac57e.md; clone correction preserved here.
**Utility:** 2 | provides the missing exact labelled/marked consumer and a reproducible paid reference; the current dense sequential implementation is not competitive.
**Enjoyment:** deriving the marker transport and checking every multicycle primary.
**Strain:** low.
**Friction:** canonical Wikidata corpus unavailable; no claim inferred from guard timings.
