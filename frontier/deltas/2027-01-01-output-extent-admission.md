claim: decoder-composition--output-extent-admission
by: claude-code
outcome: done
evidence: research/composition-probes/output-extent-admission/README.md, research/composition-probes/output-extent-admission/PREDICTIONS.md, research/composition-probes/output-extent-admission/results/
verdict: STOP (the held-out file misses the frozen speed rule)

**What was asked:** use the 0.5.42 prices to find work that can really be removed from rank and wiring, traversal or output, without repeating A1's or C4's failed rearrangements.

**What I found:** the largest single cost is kernel time on fresh output pages, 210.7 of 1,002 core ms. The repair left open in December, 2 MiB output pages used only when enough free blocks exist, avoids the loss on fragmented memory. On a 4-core VM it takes 0.934 [0.918, 0.950] of the time on Wikidata x4 but 0.982 [0.973, 0.992] on a held-out Wikidata file, where the rule asked for an interval below 0.97. A third to three quarters of the system time saved returns as user time, which fits pages zeroed too long before they are written. Repriced with that, the i9 would gain about nothing. Nothing in rank, wiring, traversal or spelling had a new mechanism priced at 5%.

**What changed:** the probe, its frozen rule and rows, one scoped dead-end row. No `src/`, queue or release change.

**What's next:** one successor, in the README: 64 KiB pages. Shipped 0.5.42 took 0.892 on both files on this VM when the host allowed them, in an exploratory run after the verdict. The library cannot turn them on, so an i9 test needs Louis to allow a host setting to be changed for the run.

**Caveats:** VM only. No cache counters, so the cause of the returned user time is inferred. The fragmented-memory comparison favours the new arm, because a refused call used the VM's 16 KiB pages and the base did not.

Utility: 3 | Prices the early zeroing of 2 MiB output pages, and separates it from page size itself.

incidents: none
