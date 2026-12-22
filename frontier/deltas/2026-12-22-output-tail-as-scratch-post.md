claim: output-tail-as-scratch
by: claude-code
outcome: done
evidence: docs/site/blog/2026-12-22-unwritten-output-as-scratch-space.md; docs/scripts/figures_output_tail.py; origin/evidence 990723b5, bde03884; bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.25/runs.jsonl; src/parallel.rs at v0.5.25

**The post on using a block's unwritten output as scratch, published after the whole-output post as the owner directed.** Ratios recomputed from the raw samples of all three i9 runs match the readbacks.

**Found while drafting:** the four-thread disagreement (adoption panel 0.854, release check 0.985) compares two decoders. The panel ran unpinned, where 0.5.25 runs four workers on the Open kernel. The release check and the scaling run pinned four threads to four cores, where it runs three workers on the eager Cells kernel, which never reaches the change (`trim_cell`, `unpinned_cell`). The base medians agree (76 against 133 ms). No single experiment ran both placements.

**The same grouping explains the thread dependence.** By workers on the Open kernel, CPU falls 10 to 14% at every count; wall falls 15% at four workers, 12% at six, 8 to 9% at seven and 1 to 6% at eight. Requests for 12, 16 and 20 threads all run the same eight workers. That the serial scanner absorbs the rest is an inference, and pinning is confounded with worker count.

**Correction to the card's framing:** the later deferred tour uses the same walk and pages, but keeps the pages in a buffer of the job's own, because the block's destination is not known until its length is.

**Utility:** 2 | a transferable technique explained to outside readers, and a standing measurement disagreement resolved from source.
