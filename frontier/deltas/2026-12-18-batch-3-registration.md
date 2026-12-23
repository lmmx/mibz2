claim: none
by: claude-code
outcome: done
evidence: frontier/claims/{resident-vs-lent,dictionary-line-index,instruction-count-ideation,backward-search-parallel-scan}.toml; frontier/blog/search-and-resident-blog.toml; research/explorations/dictionary-line-index/SCREEN.md; frontier/dead-ends.tsv row; inputs #3686, #3688, #3690, #3666, #3674

**What was asked:** the owner asked for a third batch of claims to be registered from today's results, using batch 2's test: a concrete mechanism, a screen result, and a stated check for each blind spot. Anything that failed was to be dropped with the reason recorded.

**What I found:**
- **resident-vs-lent** (open, review). The frozen i9 rule for `bench-worker-resident-decode-i9` decides only `res:2` against decode-then-consume. Lent against resident is reported but decides nothing. No arm prices fill-free construction, which was not rebuilt (KILL #3678 stands), and no arm has the arena without consumption in the worker. On the VM, `lent` was 0.55-0.67 and `res:0` 0.55-0.65 of base for hash, newline and tokeniser, against `res:2` at 0.57-0.86.
- **dictionary-line-index** (open, prototype). The paper screen (SCREEN.md) finds that the tape alone loses to backward search on a line count: about 0.72 of a decode, against 0.41.
  - As backward search's exact path for the 37 of 233 newline blocks it cannot certify, the tape projects 0.83-0.89 of backward search and 0.34-0.37 of a decode. That passes, narrowly, for one named class: exact line count and line-numbered access.
  - Grep on lines containing a key was dropped. It needs the chase for order: c3 and R2-C1. It now has a dead-ends row.
  - The prototype must first price the rival: backward search certifying the count bytes itself.
- **backward-search-parallel-scan** (done). The backward-search prototype already scans block magics on the pool, with an in-order chain check and a fallback to `Scanner` at the exact bit. That is in #3690's README, step 1, along with malformed parity on every route. Pointer recorded.
- **instruction-count-ideation** (open, research). Round 3, at least 15 ideas, each against its nearest dead end. It adds a fourth blind-spot check, branch-misprediction exposure, because both measured losses of R2-A2 came from mispredictions.
- **search-and-resident-blog** (blocked blog card). It unblocks when both i9 readbacks are merged.

**What changed:** four claims, one blog card, SCREEN.md, a dead-ends row and this delta. model-calibration is unchanged and still open, unheld. Open claims go from 20 to 23 of 25.

**What's next:** fire a `swarm` for search-and-resident-blog once both i9 readbacks are on master. The other claims are takeable now.

**Caveats:** the dictionary-line-index screen is paper arithmetic on one block's Cachegrind stage counts and backward search's certification counts. Its margin over the floor is small, and Fallback blocks are not modelled.

**Incidents:** none

**Utility:** 2 | The i9 run's question gets corrected before it spends two hours, and the last construction-based deliverable route is narrowed to the one place it could pay.
