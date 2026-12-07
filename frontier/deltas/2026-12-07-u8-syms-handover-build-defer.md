claim: u8-syms-handover-build
by: claude-code
outcome: done
evidence: origin/master 44d117be20; 72af68ae94 (#2339, the card's last revision); 6ea72c3249 (#2394, the only premise commit since); docs/notebook/2026-11-28-explore-u8-syms-handover.md (handover table); c5d26f73b8991a4c2a3d1aa203b82e78b9b712c7:research/composition-probes/u8-handover-current/README.md; frontier/claims/decoder-composition.toml (lead 7 memory-traffic budget, d506225198, 24453c87e6); origin/build/u8-syms-handover ffac2b97, origin/build/u8-syms-handover-v2 c1f0eaa6

**What was asked:** `take one`; the consolidation sensor named this idea for a changed premise (fingerprint `d9606424d9b0`). One bounded decision.
**What I found:**
- *The premise change is empty.* The only premise commit since #2339 is the revert #2394, which restores `src/parallel.rs` and its neighbours to the bytes of `v0.5.23`. The handover is still `Vec<u16>` on master (`src/block.rs:35`, `read_item`), so the question stands as written.
- *The one new lever on master does not reach it.* Decoder-composition lead 7 now prices DRAM bytes per decode: about 3.0 GB for the all-real screen decode against roughly 1.8-2.9 GB affordable at 83.88 ms. This claim's whole Wikidata handover is 47.64 MiB as `u16` and 23.82 MiB as `u8` (the 28 November census, 24,978,868 symbols). Even if every handover byte went to DRAM once written and once read, the saving is about 48 MB, near 1.6% of the 3.0 GB; and a handover buffer holds at most 199,770 Wikidata symbols (about 390 KiB as `u16`), reused per worker slot, so most of it stays in cache. It is not a byte-budget lever.
- *The CPU evidence is unchanged since the last retain.* The 2 December VM screen found no paid gain, and the independent `u8-handover-current` probe was INCONCLUSIVE on wall with a 0.9956 Wikidata instruction ratio (0.9877 text, 0.9419 random). The residual is real but small on the primary corpus and is larger off it.
**Decision:** Defer (retain at `idea`, P2; card, question and frozen stop test unchanged). Named levers that reopen it: (1) physical i9 evidence that the residual (the flush store, the `u8` front's first pass, about 2 MB RSS) pays on Wikidata; (2) a decoder change that makes the serial scanner or the worker front the binding stage at the target, where a 0.4-1.2% instruction cut becomes wall; (3) an owner priority on the `random` and `records` corpora, where the probe's 5.8% instruction cut is largest. The preserved ports `ffac2b97` and `c1f0eaa6` remain the starting point. Do not re-take this claim for a premise change that leaves the `Vec<u16>` handover and these levers as they are.
**What changed:** This delta only.
**What's next:** Nothing until one of the levers appears.
**Caveats:** The byte bound is arithmetic from the census table, not a memory-controller measurement; the cache-residency point is an argument from buffer size, not a counter.
**Incidents:** none
**Utility:** 1 | Quiets a repeat sensor hit with a quantified reason the newest lever does not apply.
**Retain obligations:** d9606424d9b0 | Premise commit is a byte-identical revert; memory-traffic budget gives at most ~1.6% of bytes; deferred to the named levers.
