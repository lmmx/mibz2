claim: decoder-composition--capture-refusal-reuses-construction
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-23-one-construction-a-block.md, research/composition-probes/capture-refusal-reuses-construction/, research/composition-probes/open-admission-recrossover/ (predictions f7140f31e5 and later, each before its timing), source v0.5.35

**What was asked:** which costs does the model not explain on distinct Wikidata and off it, and what computation removes them?
**What I found:** (1) `decode_parallel`'s direct route built a block twice whenever its capture was refused (4,096 or more RLE1 runs: indented JSON, generated source). Walking the first construction takes 0.74 to 0.77 of the planning time on those blocks. (2) Open's 0.27 n cap, fitted in November on the benchmark's 233 blocks, refuses 21 of 948 full blocks in the first 1,200 of a dump, and Open is faster on all 21 (median 0.62 of Segmented). (3) CI's `runs` guardrail then showed the raised cap 51% slower at 4 threads: the settle searched a block of long runs again for every page. Declining it at the first is level again (VM), and stands alone: v0.5.35 already pays it on such text (89.8 to 53.7 ms). (4) #3932 found 1 and 2 independently and stopped 0.33 n, so the cap is now its 0.30 n. The other stages carry over from the benchmark file within 15%.
**What changed:** the record, the i9 recipe `bench-one-construction-i9`, one queue card, one dead-end row. `src/` is untouched here; the change is on `fix/direct-route-one-construction` (build once, the settle's early decline, and the cap at 0.30 n), under the card `open-build-once`.
**What's next:** independent review of the recipe, a queue row after `contended-first-touch-queue` releases the file, then the frozen rule decides each commit.
**Caveats:** VM only, wide intervals on whole calls. The refused Wikidata blocks are all in the first 1,200; 1,487 from later in the same prefix include none. Neither change touches the 10 GB/s workload.
**Incidents:** none
