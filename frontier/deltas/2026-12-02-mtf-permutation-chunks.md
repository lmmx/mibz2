claim: decoder-composition--mtf-permutation-chunks
by: codex
outcome: done
evidence: research/composition-probes/mtf-permutation-chunks/README.md

# Independent rank-labelled MTF chunks

Established the exact relabelling and associative-prefix law for MTF chunks,
including RUNA/RUNB seams, EOB, truncated runs and ordered block-cap/run-weight
errors. Added event-based and state-only two-pass references, plus an adapter
recovering final permutations from output so a native SIMD decoder need not
expose its private list.

Both implementations pass 118,358 byte/count/error comparisons each; 14,049
composition triples, 472,885 permutation recoveries and 16,000 shuffled schedules
also pass. Twelve independent forward-encoding fixtures recover their known
last columns. All raw evidence and the initial code pin are retained.

The logical cost census rejects compact events as a universal scratch saving:
on two 32 KiB source-text fixtures they require 116–120 KB with an 8-byte layout.
State-only replay removes that scratch while duplicating local rank work.
Native paid speed and RSS remain unmeasured because Rust is unavailable; no
production, unsafe, adoption, queue, or target-machine claim follows. The next
concrete native three-arm comparison and complete cost ledger are in the record.
The exact operation is complete; native validation is explicitly outstanding.

**Sensed:** priority acquisition for #2253 refused due to a live overlapping
bootstrap-recovery reservation; respected it and chose distinct composition work.
**Incidents:** persisted `swarm/incidents:2026-12-02T161058Z-ca0d90.md`.
**Utility:** 2 — usable intra-block composition primitive with a memory obstruction
and exact error discipline; no evidence yet of a decoder throughput gain.
**Enjoyment:** 3 — the relabelling law connects a serial kernel to parallel prefix.
**Strain:** 1 — missing native compiler bounded the result to structural evidence.
**Most enjoyed:** finding a state-only rescue after event storage lost.
**Friction:** native paid validation needs a compatible Rust environment.
