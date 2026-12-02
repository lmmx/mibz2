claim: segmented-scratch-rss-trim-rescue
by: claude-code
outcome: done
evidence: master efdbe4bc04e8c4ef96758db7b4c522d35b9e791d; PR #1940 closed unmerged at d73352924abc07102f7e9c8e1198f26f991570d7; hold/low-thread-open-unification c7a9c0c925227007d7625a2277edf1e99f51815b (released = true); 0e422376d2abf3317c20c05d1ec106402bc8cdf5 vs a176654b8c45a3b6c811d9f7d4dea962987cd507

**What was asked:** consolidation (`claim segmented-scratch-rss-trim-rescue --consolidate`; brief reason: premise changed on master, fingerprint fca44d1c4828).
**What I found:** the card's own reopen condition is met. #1940 closed at 12:11Z with its i9 STOP recorded under `low-thread-open-unification`; that hold's lease reads `released = true`; no live origin hold owns `src/{bwt,runs,coop,trace,parallel}.rs`. The only `src/` commit since the #1819 base `a176654b` is `cc2dfab6` (ideal construction and `src/open.rs`), so `0e422376`'s source diff still merges with no `src/` conflict. Open claims were 9 of 12.
**What changed:** `segmented-scratch-rss-trim-rescue` blocked -> open; `segmented-scratch-decoupled-flush-rescue` idea -> open (both mechanism `segmented-scratch-arena`, so mutually exclusive when held). Dated paragraphs record the pins and that the decoupled flush is the cheaper first route while §2a stays available. No stop test, gate, evidence or verdict changed.
**What's next:** acquire `segmented-scratch-decoupled-flush-rescue` ordinarily and implement its boundary contract on current master. The other three cards deferred by #2251 (`fallback-walk-footprint`, `mtf-fold-streaming-admission`, `scanner-adaptive-seam-composed`) also meet their reopen condition, but only one open slot remains after this; their consolidation is left to the next taker.
**Incidents:** none
**Utility:** 2 | restores acquirable decoder supply on a validated memory-plus-multithread gain; bookkeeping only.
