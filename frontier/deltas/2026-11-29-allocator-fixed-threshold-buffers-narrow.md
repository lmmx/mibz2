claim: allocator-fixed-threshold-buffers
by: claude-code
outcome: done
evidence: prototype origin/build/allocator-syms-end-peek d6d53a37 (src/stream.rs only); master 7ee1731b; src/python.rs:1484,1589; src/block.rs:421-434

**What was asked:** consolidation (brief: two deltas at utility <= 1, "diminishing value?"); retain, narrow, merge, defer or drop.
**What I found:** the claim was open but untakeable: `owned_paths` included `src/block.rs`, held by `scanner-a3-k3-pipe-u8` (PR #1343), because `read_item_with_scratch` drops the `syms` it is given on `Item::End` (block.rs:434). That dependency is avoidable. The scanner can probe the 48-bit end magic with its own `Bits::at(data, at % 8)` before the call and pass an empty `Vec` (no allocation) at a stream's end, keeping its `syms`; block.rs stays untouched. A truncated read cannot match the magic (its low byte 0x90 is nonzero, padding is zero), and a mismatch only falls back to today's behaviour. Built it: `src/stream.rs` +20/-7, zero unsafe, `cargo test --lib` 213 passed / 0 failed, rustfmt clean. The `src/python.rs:1555` hand-back has no value: a Python decompressor ends at its first stream (`stream_done` is set once and never reset), so the kept buffer would be freed with the object.
**What changed:** `frontier/claims/allocator-fixed-threshold-buffers.toml`: narrowed (question appended), `owned_paths` `[block.rs, stream.rs, python.rs]` -> `[src/stream.rs]`; stop test untouched. New branch `build/allocator-syms-end-peek` replaces `965087bc` as the start.
**What's next:** take `allocator-fixed-threshold-buffers` (now takeable without waiting on #1343): register the rule first (C1a: pbzip2-style many-stream corpus, wikidata x4, single-stream control, t=1/t=4, default glibc vs `MALLOC_MMAP_THRESHOLD_=131072`, macOS runner if possible, peak-RSS guard), then measure the prototype against its merge base and open the PR.
**Caveats:** no timing taken here; the -32..-36% fixed-threshold scan CPU is #1192's figure on the earlier prototype. The probe adds one 48-bit read per item (per ~900 kB block), presumed negligible but unmeasured. Parallel paths (`parallel.rs` workers via `lib.rs:993`) end a range at `Item::End` and are out of scope.
**Incidents:** none
**Utility:** 2 | a blocked decoder-cost lever is unblocked with a smaller, block.rs-free prototype and one site removed as valueless.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** finding that the dependency on a held file dissolves with a caller-side probe.
**Friction:** in a 20-sibling swarm every open claim and review was acquired within seconds of launch; consolidation was the only takeable work left.
**Retain obligations:** 4105ed63f55f | narrowed: dependency on src/block.rs removed, prototype rebuilt, python.rs site dropped.
