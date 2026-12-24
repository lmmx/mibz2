claim: decoder-composition--run-text-fold
by: codex
outcome: done
evidence: research/composition-probes/run-text-fold/README.md, METHODS.md §P, LOG.md, finalprices.txt, RECORDS.tsv, checks-final.txt, unseen-windows.txt, J3/totals.txt, M3/totals.txt. Control 1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b. Training lock e4d7db3c8. Evidence 2dcf690f6.

**What was asked:** Discover exact variable-length words from the last-column runs and origPtr. Finish at the minimum-group bound, exhaust small cases and charge the frozen construction against a 20 ms fresh Wikidata ×4 saving.
**What I found:** For fixed successes with contiguous LF images per core, gap intervals form disjoint trees. Transporting both endpoints until a safe cut gives the exact minimum. Even two runs can require n cells. Checked 73,347 marked cases, 9,414 Rust partitions and 95,837 arbitrary success sets, rejecting 1,451,162 smaller partitions.
**What I found on Wikidata:** λ=8, 4,882,688 groups on 233 primary Open blocks. The queue still needs 18,897,130 overlaps. At 7.40 ns this costs 7.07 ms extra wall. Even granting free terminal pooling saves only 18.08 ms. The 116-block holdout and 328 new CRC-distinct admitted blocks cost 0.786 and 0.877 ns/row pooled against 0.746 allowed. All 525 new blocks passed the independent window controls.
**What changed:** A research-only proof, reference, locked experiments, raw record archive and scoped STOP entry. The earlier complete disposable J3 and M3 decoders both lost in paired fresh calls on the four-vCPU VM. Production, programme and queue unchanged.
**What's next:** Integrate the record under ordinary gates. No further mechanism, reader, workstation validation or adoption is justified under this investigation.
**Caveats:** The minimum is conditional on the predictions. The gate uses transferred unit prices and the 0.5.35 planner. No timed P decoder. Full control orbits used to verify counts cannot supply the algorithm.
**Incidents:** none
**Utility:** 2 | exact minimum, executable counterexample and measured-price stopping rule.
