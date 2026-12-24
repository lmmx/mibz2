claim: explore--output-page-install
by: claude-code
outcome: done
evidence: docs/journal/2026-12-23-output-page-install.md, research/explorations/output-page-install/PREDICTIONS.md, research/explorations/output-page-install/results/
verdict: STOP (both install arms fail the frozen VM rule)

**What I found:** handing the kernel finished output pages (`UFFDIO_COPY`) removes the zero-fill and 97% of the faults of a fresh `decode_parallel`, and is worth 0.953 [0.915, 0.993] on Wikidata x4 and 1.007 [0.968, 1.047] on distinct blocks on the VM. A copy replaces the zeroing and the page still has to be allocated. Combined with settling each block in the planning job (no retained tape, no dictionary edit, no second CRC) it gains 6.7% on both, just short of the rule, on a route the i9 has already found about 5% slower.

**What changed:** two scoped dead-end rows, the journal entry and the research overlay. No `src/`, queue or release change.

**What's next:** nothing here. The boundary worth finishing is retained ranks together with the early block length, which `research/program-retained-ranks` is building.

**Caveats:** VM only, default build only; no mutated inputs or safety review.

Utility: 2 | Closes the last untried way of supplying 4 KiB output pages and prices the retained tape against the constructor it excludes.

incidents: none
