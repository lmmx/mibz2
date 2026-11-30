claim: segmented-scratch-rss-trim-rescue
by: claude-code
outcome: partial
evidence: PR #1819; build/segmented-scratch-rss-trim-rescue; e377971c cherry-picked onto master a176654b; docs/journal/2026-11-30-segmented-scratch-rescue/registration.md

**What was asked:** rebase the stopped segmented scratch arena onto master, re-verify gate 1, freeze an i9 C6 adoption registration under PERFORMANCE-POLICY §2's memory-gain rule, and get it reviewed and queued.
**What I found:** `e377971c` cherry-picks cleanly onto master `a176654b`. One premise in the claim had gone stale: #1783 touched `src/parallel.rs` after the claim was written, but in the dispatch table, not the `seg.bufs` accounting the arena changes, so there is no conflict. `reserve_tt` always leaves capacity `>= need`, so the AVX2 fills' raw writes up to `n + 8` stay in bounds. fmt and clippy (default, trace, forward-anchor-lanes, walk-stats) are clean. Local test and parity results: see PR #1819's comment.
**What changed:** the candidate source; `bench/segmented_scratch_i9.py` and 12 scoring tests; `.just/segmented-scratch.just` (`just submit bench-segmented-scratch --base-ref=a176654b8c45a3b6c811d9f7d4dea962987cd507`); the frozen registration; claim to `review`, pr 1819.
**What's next:** an independent C6 review of the exact head, the registration, the recipe and its tests (`take-review segmented-scratch-rss-trim-rescue --pr 1819 --head <sha>`); then the ready tag and queue entry under standing authorisation. Read the bundle: on PASS, merge #1819; on STOP, add a scoped dead-end row. Choices fixed before data, for the reviewer to judge: the claim's "1T and/or 8T" is scored as either one; text 4 and 10 are reported but not scored for gain; every cell uses the unpinned public `mibz2`; a run with allocator tunables set is void.
**Caveats:** no Wikidata corpus here, so Wikidata parity is checked only by the recipe's pre-timing parity on the i9. Miri is left to CI's `miri_` job, not run locally. The arena is a single ~1.1 MiB `Vec`: under a fixed mmap threshold of 512 KiB or less it would add one mmap/munmap pair per worker (claim, finding 2). On current master the threshold has ratcheted to 4 MiB, so this run does not exercise that case.
**Incidents:** none
**Utility:** 2 | gives the starved i9 queue a ready, conflict-free memory candidate with a frozen gate, once it has been reviewed.
