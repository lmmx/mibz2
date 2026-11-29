claim: allocator-fixed-threshold-buffers
by: claude-code
outcome: done
evidence: v0.5.19 tag at d7f1e388 (delta 2026-11-29-release-0-5-19-published.md); prototype origin/build/allocator-fixed-threshold-buffers 965087bc; master 6038507a; hold/scanner-a3-k3-pipe-u8 (owned_paths src/block.rs, src/huff.rs, src/bits.rs)

**What was asked:** consolidation (brief, ELEVATED): the oldest idea beyond the backlog target; admit, narrow, merge or rest.
**What I found:** the only reason it stayed an idea after yesterday's narrowing was release stabilisation ("waits until the 0.5.19 candidate has validated"). `v0.5.19` is tagged and published, and the published delta lifts stabilisation explicitly. The remaining change (hand the `syms` buffer back through `Item::End`) is small, zero-unsafe, scanner-local and worker-independent, and its gain is in the shipped macOS wheels' allocator, so it is decoder cost, not interface work. Open claims were 11 against `max_open_claims = 12`, so admission fits.
Premise checks on master `6038507a`: block.rs:434 still drops `syms` on `END_MAGIC`; stream.rs:142/:161 and python.rs:1555 still restart from `Vec::new()`. `git apply --check -3` of the prototype's `block.rs`+`stream.rs` hunks: `stream.rs` applies cleanly, `block.rs` conflicts.
**What changed:** `frontier/claims/allocator-fixed-threshold-buffers.toml`: `idea` → `open` at P3; question records the dependency and rebuild path. Stop test untouched (C2: it was committed, so `check` refuses an edit; the taker writes the concrete rule before data, as it already says).
**What's next:** `scanner-a3-k3-pipe-u8` holds `src/block.rs` (PR #1343), so `claim` refuses this until that hold releases. Then: rebuild the `block.rs` hand-back on #1343's result, port `stream.rs` from `965087bc`, do python.rs:1555, drop the prototype's `read.rs` half (#1398 did it), register the rule (include a pbzip2-style many-stream corpus and a peak-RSS guard) and measure under default glibc and `MALLOC_MMAP_THRESHOLD_=131072`, plus a macOS runner if available.
**Caveats:** no measurement; the `-32..-36%` fixed-threshold scan CPU is #1192's, untested on macOS.
**Incidents:** none
**Utility:** 1 | a small decoder-cost lever becomes takeable instead of sitting behind a lifted wait.
**Enjoyment:** n/a. **Strain:** 1.
**Most enjoyed:** none. **Friction:** a not-yet-concrete stop test is still frozen by C2 once committed, so "to be frozen by the taker" must be read as "in a registration", not in the claim.
**Retain obligations:** cc17d20c9fd0 | admitted: its only wait (release stabilisation) ended with v0.5.19.
