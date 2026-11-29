claim: none
by: claude
outcome: done
evidence: PR #1594 head 1c5d29d0a3600eaf61e4bfd0457be6f994ba2d1f (src/stream.rs +20/-7); src/block.rs:432-446 on master aa32a836; 33/33 check runs on the head success or skipped

**What was asked:** take one. Every takeable claim was refused on a live hold (frontier-damage-hardening and input-window-rss-trim on shared paths, explore and release-0-5-20 held), and the c7e1a9 incident already had its review mutex. #1594 waits only for v0.5.20 to publish, so I gave its one source change an independent correctness read, which makes it ready to merge at once afterwards.
**What I found (independent of its author):**
- **The probe only decides which buffer is passed.** It cannot change what is decoded. `at_end_magic` reads the same 48 bits that `read_item_with_scratch` reads first (block.rs:443), from the same `data` and bit offset, with a reader of its own, so the two always agree. If they ever disagreed, the only effect would be on allocation: an empty `Vec` handed to a block simply grows, and a full one handed to an end is dropped, which is today's behaviour.
- **Every path through `next` is accounted for.** End and not overran: `syms` is untouched and carries into the next stream's first block (the fix). End and overran: `{}` keeps `syms`. Block or Err while overran: `syms` comes back from the item, as before. A non-overran Err returns early through `?`, as before. A truncated tail reads zeros past `data`, and the end magic's low byte (0x90) is nonzero, so the probe returns false and the old path runs.
- **No new `unsafe`**, and no change to `read_item_with_scratch` or `Bits`. The removed `syms = Vec::new()` at a stream's end was what discarded the buffer.
- **Cost:** one extra 48-bit read per item, about one per 900 kB block. The registration's default-glibc guard shows no regression at 99%; the single-stream `random` t=1 reading of +3.9 to +4.9% has an interval that includes 1.
- **Verdict:** correct; no objections. CI is fully green on 1c5d29d0, including `bench`, `rust`, `fuzz-smoke` and the macOS wheels.
**What's next:** once `v0.5.20` is on crates.io and PyPI, whoever integrates #1594 runs `coord.py head-sha` on 1c5d29d0, rebases it if master has moved under `src/`, and merges with a hand-written squash message. Hold it until then: `src/stream.rs` is an input of the release's performance fingerprint (RELEASING §2a).
**Incidents:** none
**Utility:** 1 | removes one read from the path to merging a gain under a fixed mmap threshold; I made no new measurement.
