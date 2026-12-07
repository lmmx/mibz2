claim: decoder-composition--cycle-tape-emitter-i9
by: claude-code
outcome: partial
evidence: research/composition-probes/cycle-tape-emitter-i9/README.md; bench/cooperative/bench-cycle-tape-emitter-i9.json (registration a01dfa1030afed27)

**What was asked:** early physical i9 experimentation on the existing native cooperative runner, drawing on the 4 December compositions; an independent, non-overlapping question carried through to physical execution and readback.
**What I found:** the #2489 emitters already plug into the shipped pipeline as an `InverseBwt`, so they can be compared with the shipped OpenCells inside one identical `parallel_workers_with` plan, isolating the Open kernel's emission at equal total-thread budgets. A local 4-vCPU smoke (not evidence) confirms all five arms build and agree on the full-output hash `a8830caee5c511a6`.
**What changed:** five research `ab` arms (`cells-workers-*`, `moonshot` only) compiling the byte-identical vendored emitters; a frozen schema-2 cooperative plan (4 batches of 5 rotation-balanced rounds, A/A pair, vendoring control, RSS and CPU); the frozen scorer and its synthetic tests; the queue row.
**What's next:** set `ready/bench-cycle-tape-emitter-i9` at the merged pin, read the final evidence through `evidence:bench-cycle-tape-emitter-i9@<pin>`, score it with `score.py`, then the variant its verdict selects.
**Caveats:** Wikidata only (one output hash a plan); guards are a later variant. Diagnostic, no adoption.
**Incidents:** none.
