claim: explore
by: claude-code
outcome: done
evidence: docs/notebook/2026-11-30-segmented-arena-mmap-threshold/ (README, mmapdrv.rs, count.sh); master a176654b vs e377971c

**What was asked:** take one; explore. I tested finding 2 of the held `segmented-scratch-rss-trim-rescue`: that its 1,134.5 KiB `SegScratch` arena stays off `mmap` only because the 4 MiB `CHUNK` ratchets glibc's threshold, and that a fixed threshold would add +8 teardown pairs at 8W, "reproducing #1660".
**What I found:** with the default dynamic threshold the arena is never mmapped (the reader's first freed 4 MiB chunk ratchets the threshold within the first few blocks), and both trees are level at about 13 rw-mmaps a decode. Under a fixed `MALLOC_MMAP_THRESHOLD_=524288` the arena adds exactly the predicted 8 maps, yet the candidate's total falls from 64–70 to 39–51 rw-mmaps (six runs each, every candidate run below every master run) and from 82–87 to 56–68 munmaps. The flat arena and capped `tt` reserve remove most of master's re-growth maps (1760 KiB 23.0 -> 4.3 a run, 936 KiB 20.0 -> 9.3). So under a fixed threshold the candidate reduces the VMA churn that hurt #1660; the local +8 is right, the net conclusion is not.
**What changed:** the notebook entry and its reproduction (driver and counting script). No claim edited: the rescue is held.
**What's next:** for the rescue's holder: slabbing the arena is an optional further cut of the last 8 maps, not a precondition for composing with `input-window-rss-trim-rescue`. Keep recording THP and malloc settings in the i9 bundle.
**Caveats:** 4-vCPU VM, 8 workers oversubscribed; counts only, no wall time or `mmap_lock` contention measured; a text-like corpus from this repo's docs, not the bench's `text`; no Wikidata; glibc's env threshold stands in for musl/macOS, whose allocators differ.
**Incidents:** none
**Utility:** 2 | removes a design constraint the rescue's claim carries forward, with a repeatable count.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** watching the ratchet fire in the strace timeline on the reader's first freed chunk. **Friction:** both recovery remedies in `brief` were taken in the minute between reading and acquiring.
