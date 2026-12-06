claim: decoder-composition--cycle-tape-i9-l3-crossover
by: claude-code
outcome: done
evidence: research/composition-probes/cycle-tape-i9-l3-crossover/README.md; research/composition-probes/cycle-tape-i9-l3-crossover/findings.tsv; research/composition-probes/cycle-tape-i9-l3-crossover/data/i9_samples_20261204T204443Z-83e58c6fcaaf.tsv; research/composition-probes/cycle-tape-i9-l3-crossover/data/i9_score_20261204T204443Z-83e58c6fcaaf.tsv; receipts/bench-cycle-tape-default-i9/20261204T204443Z-83e58c6fcaaf/ (bundle sha256 6aa591b0…)

This was the first physical i9 test of #2489's decoupled Open emitters as drop-in kernels of the **default** decoder at its own unpinned operating points: 4-10 threads asked, and at 10 the default's 8 trimmed lazy workers. It complements #2501's untuned `Plan::Workers(t)` screen.
- **Registration and run:** registered as a schema-2 cooperative experiment (#2505, two independent pre-data reviews) and run on the existing native runner at `83e58c6f`. Four batches, 303 s of the 900 s budget.
- **Validity:** the complete grid was verified (672 cells, one output hash), every A/A cell was valid, and the operating-point check passed (10 cores, 20 CPUs, no quota, no throttling).
- **Frozen verdicts:** both candidates are MIXED. The cycle tape (E2v2_W1) also exceeds the RSS limit at 8-10 workers. By the frozen rule, no variant runs.
- **Descriptive reading, against the A/A twin:**
  - E1_W0 (zero extra heap) gives a steady 0.963 [0.949, 0.978] pooled wall ratio with no RSS cost.
  - E2v2_W1 wins 6-12% at 4-7 workers. Its gain fades to 2-3%, not significant, at 8-10, where 8 tapes add 6-8% peak RSS. This is the shared-L3 fade the question anticipated.
  - At 10 threads asked: default 4.03 GB/s, E1_W0 4.44, E2v2_W1 4.37 (Wikidata x1).

**Next:** a C6 transfer-confirmation registration of E1_W0 as the default's lazy Open kernel, with per-corpus guard plans. It is outside this diagnostic's scope, which allows no production adoption. No unsafe code was added.
**Utility:** 4 | first i9 evidence at the default's real operating points; separates the zero-heap emitter (steady, memory-neutral) from the cycle tape (large at few workers, fading near the 8-worker ceiling with RSS cost); names the production candidate.
