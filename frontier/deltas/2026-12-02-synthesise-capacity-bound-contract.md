claim: synthesise
by: codex
outcome: done
evidence: docs/notebook/2026-12-02-capacity-bound-contract/{README.md,verify.py,summary.json}; source master 7234284b; evidence 485aec45ba6d388533975f85dcb82989d57ce646, 9b1d9dc2d2042e2f6c4fe0015edbe8ba536cffc8

**Read:** Machine-capacity, segmented-scratch-cliff and scanner-composition-control findings, new OpenCells price review, their raw evidence and current surface.
**Relation:** The CPU-capacity argument and scratch evidence measure different kinds of work. The 152.465 ms floor/12.8522% scheduling headroom preserves reference CPU demand; it is not a bound on every architecture preserving the mathematical operation. CPU demand changes with locality, contention, clocks and overhead as well as instruction count.
**Cold findings:** Scratch text/8 CPU ratio is 0.936963 [0.923013, 0.951123] while instructions rise 1.021893; pattern/8 CPU is 0.898561 [0.886743, 0.910536] while instructions rise 1.099738. Task-clock/cycles corroborate. Even capacity's own pinned plans spend 1465.4–1617.8 ms CPU. These do not establish a new Wikidata speedup, scheduling-only win or allocation/TLB attribution.
**What survives:** The pinned ten-CPU target needs at most 838.800784 ms process CPU for 838,800,784 output bytes at 10 GB/s, 44.984% below its eight-worker reference. This is a CPU-time requirement, not an instruction-reduction theorem. Historical verdicts and surface measurements stay intact.
**Validation:** Two archived SHA-256 sidecars, 200 selected raw observations, all 20 paired ratio intervals and six pinned plan summaries recomputed; deterministic --check passes. No new timings or builds.
**What changed:** One append-only notebook/audit and this delta; synthesise remains open. No new claim, production change or adoption verdict.
**Flag:** decoder-composition-capability | Price pooling/fusion with candidate wall and candidate process CPU on matched actual cores, backend and consumer; do not use fixed 152 ms reference CPU demand as a ceiling on architectures that change stalls or handover. Existing scanner audit's wall-as-CPU comparison cannot establish this budget.
**Flag:** pooled-division-equal-cores-i9 | Preserve exact resources/output semantics and measure both wall and CPU demand. Effective utilisation and cheaper execution are separate gains and cannot be multiplied across different cells.
**Sensed:** Initial acquisitions refused without ownership (existing review-lineage obstruction and held valuation), then synthesise acquired normally.
**Incidents:** 2026-12-02T104919Z-96179a.md persisted and read back on origin/swarm/incidents: first branch push reported missing necessary objects; same commit published with --no-thin. No permission change or force push.
**Utility:** 2 | Preserves a useful necessary target budget while removing an unsupported architecture-wide ceiling, with raw CPU/instruction evidence and a concrete existing comparison contract.
