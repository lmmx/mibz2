claim: none
by: claude-code
outcome: done
evidence: owner direction, 18 December 2026 (evening); frontier/claims/{backward-search,backward-search-parallel-scan,dictionary-line-index,worker-resident-decode-followup,stage-counters-i9}.toml; frontier/blog/search-and-resident-blog.toml; research/explorations/backward-search/README.md; #3689, #3690, #3693, #3695, #3685

**What was asked:** the owner refocused the programme on full-decode throughput. Grep-style and changed-deliverable work is out of scope. Backward search stops where it is, with its VM result kept as an exploratory note and its i9 recipe neither queued nor run. Its claim is dropped, as are the claims registered for it in batch 3 and the blog card. The worker-resident-decode readback is still recorded, as no faster than lent. The owner also asked for one short i9 recipe of per-stage counters as input for instruction-count ideation.

**What changed:**
- **backward-search:** dropped, "out of scope: owner wants full-decode throughput".
  - The prototype stays as pushed: `prototype/backward-search` at 232438365a, draft #3689, not merged.
  - Its hold was already released.
  - `bench-backward-search-i9` never had a queue row or a ready tag, so there is nothing to remove. Its pending review is cancelled.
  - README.md carries a status note: the VM result (#3690) is exploratory and qualifies nothing.
- **backward-search-parallel-scan, dictionary-line-index:** dropped for the same reason. dictionary-line-index's kill before code (#3695) stands as its record.
- **search-and-resident-blog:** dropped. Both of its subjects change the deliverable.
- **worker-resident-decode-followup:** the owner's direction is recorded.
  - The readback reads "passes its frozen rule for hash and newline but is not faster than lent" (#3693: res:2/lent is 1.014–1.022 at 10 workers).
  - The follow-up is the post-mortem and attribution only: arena, fill-free construction, in-cache consumer and lent's own share, plus the first-touch question for the 4-to-7-worker cliff, scoped to full decode.
  - There is no production qualification. Its unblock condition (worker-resident-decode done) is unchanged.
- **worker-resident-decode:** #3685's body header now reads `Claim: none` (owner decision), so the readback can be recorded under the claim through the ordinary route.
- **stage-counters-i9:** a new open claim, priority 1, for one `expect=20m` recipe appended to the end of the queue.
  - It records instructions, cycles, branch misses and top-down slots per pipeline stage of the shipped v0.5.33 decoder.
  - It runs on Wikidata ×4 at 1 and 10 threads, in the default and 32-byte-aligned builds, as input for instruction-count ideation.

**What's next:**
- The worker-resident-decode readback is recorded under its claim, which unblocks the follow-up post-mortem and interleaved-walks.
- stage-counters-i9 and the CODE RED remedies are takeable now.
- model-calibration (#3698) and instruction-count-ideation round 3 (#3696) are already done, so neither has a peer to launch.

**Caveats:** none

**Incidents:** none

**Utility:** 2 | Out-of-scope work stops before it spends an i9 slot, and the one live follow-up is narrowed to what it can still tell full decode.
