claim: decoder-composition--local-finish-schedule
by: claude-code
outcome: done
evidence: research/composition-probes/local-finish-schedule/ (README, RULE.md, results/); archived i9 rows output-reuse/run-20261222T210833Z

# Rescheduling the direct route can save about 3% at most; four orderings removed, none pays

- **Bound (i9, archived rows re-read):** call time less CPU over workers is 4.2 of 136.5 ms on Wikidata x4 and 6.8 of 232.2 on 1,200 distinct blocks. 10 GB/s needs 39% off x4, so it has to come from CPU work. Text is different: 5.2 of 13.9 ms.
- **Placement does not need inversion:** `edited_length` has the exact length before the chase. Publishing it there cuts cross-worker finishes on x4 from 290 to 122 of 932 blocks, with no resolved gain (0.987 [0.958, 1.019]). An oracle with every length gives 0.969 [0.938, 1.001] and 1.004 on distinct.
- **Worker-owned teardown: STOP.** The serial time after the join falls from 1.24 to 0.22 ms on text, but the first call does not (1.007 [0.984, 1.031]; 1.004 [0.984, 1.024] on 4 KiB pages) and CPU rises 2 to 3%.
- **Replicates #3912,** which tested the same teardown independently and also stopped it. New here: the i9 bound, early placement, and a likely source for the i9 kept-scratch gain it left open (2.0 of 2.3 ms on x4 is serial or idle time).
- **Magic pre-pass:** about 1.1% of the wall at 4 workers, all of it. Not built.

What's next: work that lowers per-block CPU. For small files, the idle share is the open question: few blocks, eight workers.

Caveats: VM, 4 workers, for every new timing; ownership arms are exploratory and leave 3 to 6% unresolved; the i9's L3 cost of waiting blocks is not measured.

incidents: none
**Utility:** 1 | an i9-based ceiling on scheduling work for this route, and one plausible fix closed.
