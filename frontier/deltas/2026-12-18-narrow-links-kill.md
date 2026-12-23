claim: narrow-links
by: claude
outcome: done
evidence: research/explorations/narrow-links/ (README, results/census.tsv, census.patch) at origin/master e1f06c29500; corpora/wikidata.bz2 SHA-256 82f65ace; decoded SHA-256 3f075e30 equal to bzip2 -dc; frontier/dead-ends.tsv row; PR #3668

**What was asked:** the claim's census first: retained rows over all Open Wikidata blocks and what a link must address, settling Neon A2's "232 of 233 blocks need 17-18 bits for `next`" against the owner's "about 143 eligible blocks", then a frozen projection before any timing.

**What I found:** a link the walk reads is one `u32` packing `(code << bits) | next`, both on the chase's critical path, so a 16-bit link must hold both. Over the 233 Open blocks of the pinned corpus: m is 65,112 to 231,600 (median 101,980, mean 114,024), so **1 of 233** has m <= 65,536; `next` needs 16-18 bits and the code 10-12, **26-30 bits a link**. The owner's 143 is reproduced exactly as m x (1 - 0.387) < 65,536: blocks that would qualify only after idea 4's 38.7% row cut, which #3654 stopped on a 7.65x dictionary inflation. At unchanged m, Neon A2's reading stands.

**Projection (frozen, nothing built):** a packed 16-bit link qualifies 0 blocks; a split `u16 next` array qualifies 1 block, about 0.03% of a whole decode (Neon A2's 6-8% at `links=1/2` over all blocks, times 1/233); a signed 16-bit relative `next` covers 62.2% of links and needs escapes on the serial chase, outside the claim's plain-load scope; 24-bit links would still miss 182 of 233 blocks and were already under the floor (Neon A2 -5.2% walk, #3661 a5 -6.2%).

**Verdict:** KILL on paper under the frozen rule (under the 8.5% floor on the qualifying blocks). No VM timing, no i9 recipe. Dead-ends row added; claim `done`. Composition with `wide-lane-chase`: nothing to compose.

**What would reopen it:** a construction that brings m under 65,536 on most blocks without growing the dictionary, or a code narrow enough to share 16 bits with `next`; neither exists at this pin.

**Authority:** the census was read-only (scratch worktree, nothing pushed from it) and the result is a disposition of the claim, which the consolidation hold `e4f7aebd668b` covers; no prototype was built, so no ordinary implementation claim was needed.

**Incidents:** none. (The one-thread `bzcat` route takes no Open block; the census ran at four threads.)
**Utility:** 2 | Settles the conflicting 143-versus-1 counts with one census and closes a tier-2 line before anyone builds it; the per-block table also serves wide-lane-chase and any later link-width idea.
