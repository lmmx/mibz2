claim: decoder-composition--program-retained-ranks
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-23-front-writes-the-first-pass.md, research/composition-probes/program-retained-ranks/ (rule frozen before any build), base 0164e72d (0.5.35)

**What was asked:** which passes of the fresh `decode_parallel` route recreate what an earlier stage already knows, and does a different contract delete one at a paid net gain?
**What I found:** two. The retained constructor can record the RLE1 edit's `ret_start` itself, so Programs no longer turn retained ranks off (`program-ranks`, about 0.982). The MTF front can queue the retained ranks and list the strips itself, so the run records and all of Pass 1 go (`front-ranks`). VM, 4 workers, fresh output, whole call: Wikidata 0.901 [0.874, 0.928] default, 0.929 [0.911, 0.947] JCC-32B; held-out c07 0.925 and 0.909 (40 rounds, corrected base). Earlier, tighter runs on c02, c05 and c07 gave 0.902 to 0.914, but their base was not exactly 0.5.35 (journal, section 5); the two bases time alike. Exact, with 7,200 damaged files agreeing with the base. Queues at F-bucket addresses STOP: with exact sizes free, the chunk allocator is worth nothing.
**What changed:** two features, off by default (`src/runs/ranks.rs` is new, with unsafe code), tests, a journal entry, one dead-ends row, and the recipe `bench-front-ranks-i9` with its scorer and predictions. No default, queue or release change.
**What's next:** (1) independent B5 review of `src/runs/ranks.rs` and FIT TO QUEUE review of `research/composition-probes/program-retained-ranks/i9/` at the PR's head; (2) queue `bench-front-ranks-i9` once `contended-first-touch-queue` frees the queue file; (3) read it back by the frozen rule. On GAIN, a production claim. Separately: the same front for the recycled-buffer readers.
**Caveats:** no i9 result. `text` may be about 1% slower (one short block tried and refused). The literal ceiling was set after `runs` failed; two chunks first read afterwards agree. No Miri run on the new loop.
**Incidents:** none
