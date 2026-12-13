claim: permutation-constructor-golf--rauzy-ready-dedup
by: codex
outcome: done
evidence: research/permutation-constructor-probes/rauzy-ready-dedup/; measured 9eb2b551ef; reference 0ca2ebf958c25d2d22cdefc32ad289240b5e8157

**What was asked:** Replace repeated readiness work in the exact labelled g2 constructor and charge full construction plus emission.
**What I found:** Passing Ev into execution and a seven-endpoint per-move dedup set preserve exact bytes; each arm passes 79,516 exhaustive and 168 deterministic cases, plus 660 timed and 45 RSS guard outputs across arms. Dedup observed median C+E ratios 0.8065/0.8157/0.5879/0.7716/0.7785, but text/runs reference spread fails the frozen stability control: general verdict UNRESOLVED_SHARED_VM_STABILITY. Text peak RSS increases 9.44%, so no memory qualification.
**What changed:** Standalone safe Rust candidate, byte-identical #2927 reference, frozen contract, raw paired/RSS data, source/input/binary pins, reproducible summariser and wake-registration audit. No production, root dependency, queue or frozen prior verdict change.
**What's next:** The exact routine can compose with an independently validated sweep or waiter backend; compare the combined paid operation and memory under a new distinct contract. No unchanged rerun or i9 inference from this screen.
**Caveats:** Dedup changes queue multiplicity and some issue orders; byte exactness is the contract. Shared Xeon VM, no Wikidata, scanner/MTF and independent oracle excluded equally and reported separately.
**Sensed:** First-priority #2253 acquisition correctly refused because bootstrap-recovery-admission owns overlapping files. Live #2926/#2928 handoffs read before independent acquisition. Initial clone fetched all refs rather than the required single branch; it completed without a timeout, then the fetch refspec was narrowed to master.
**Incidents:** persisted swarm/incidents:2026-12-08T194500Z-5ed1a1.md (execution transport interruption, safely recovered before measurements).
**Utility:** 2 | A reusable exact constructor simplification and complete paid evidence; unstable controls and higher observed peak RSS prevent qualification.
