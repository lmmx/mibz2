# A fixed landing address and one late decision

[From moving ownership](../landings/README.md) · [Construction](solve.hpp) · [Directory](shared.hpp) · [Checks](verify.cpp) · [Counts](totals.txt)

One can remove **both** ordered directories. Keep the original base action at the end of every jump. It is the same at all offsets, even when the last action used to make it is itself a jump. Call this the last strip. All positions using that jump arrive in its one L interval. A last strip gives a direct read of the current continuation, with no change of owner, even while closures are in progress. The jump carries that strip from its birth.

## Only the first contact needs a name

Keep the L intervals in the order they originally came in and assign one continuation to each. At opening of X store the incoming last strip *at this very rank* in the frame. It lies in the future interval I of X. At publication of X cover the incident L intervals by moving in either direction from this saved address, including when the publication has been delayed. Every boundary strictly crossed belongs to just one I. Total contacts at most r+p−1 when p>0. Each publication provides its own search start. On a future use the same last strip is already present. The proof implementation reconstructs the order released by the earlier index builder, so pays for this availability.

Mark the incident strips with an ID if covered, its negative if only partly marked, zero before any mark. On a second contact with a partial strip allocate a vector at K-rank resolution and post both replies there. The same code system operates one step deeper, allocating individual slots only at the second distinct contact in a cell. All such arrays combined occupy at most n individual slots and n/K plus r coarse slots. More precisely use just the widths refined in each sum. At each level a multiple-contact state has a separate negative address below −n. IDs fit in 1 through n since their I are disjoint. Any future lookup takes at most three levels and one containment test. Marking time includes initialization, recording all newly covered positions on the fine level and replaying the earlier sole reply when a cell is first refined. A stale mark inside I is correct until the first return to primary. Use the same marked-lap stopping rule as [before](../addresses/README.md).

## A choice can be acquired before closing the frames

On arriving in a strip at x, read the incoming code **before** processing closures. A positive answer even gives the landing strip, avoiding its search from a preceding literal. No later marking can invalidate a positive. If it gives zero, is that definitive too?

**Only immediate self-return can change this choice.** Suppose x lies in a new posting at this arrival. A pending answer released by the narrowing of its parent cannot do it. If its first use was d steps after the parent start, then before narrowing its whole interval comes from the same parent strip at that offset. Reaching x later inside the same parent would give another such parent strip in the interior. This contradicts the stopping condition. Even landing at or above parent priority cannot be in this pending interval since its strip has strictly lower priority. Therefore the posting must be made by the immediate closure at x. Its final step lands in the very strip it started in, and its translation is nonzero. A zero shift would close an earlier orbit before reaching the isolated primary. Just compare against the interval being posted. No reread of the address directory.

[Small exact witness](first.txt) from [enumeration](first.cpp). L=1110000, p=0. At ranks 6,2 in the orbit 0,3,6,2,5,1,4 the first use posts [5,7) with delta −1. Rank 5 was a miss on arrival. The new instruction can immediately supply its two letters. The code checks impossibility of deferred or non-self late answers on every instance.

## Physical size

Every output and request count checked against the [serial study](../addresses/README.md) and dense stable inversion. 431 blocks on four priority orders at K=32, four additional sizes for J. The same eight cases on 48,110 tiny columns. Address and undefined behaviour sanitizers on the original four tiny suites and five pinned blocks. The raw output includes RLE1 control positions.

J x1, 929,459 postings, 2,400,826 incident strips. 10,562,096 of 15,372,016 nonsingleton decisions taken by one direct code on arrival, of which 2,164,076 positive. The earlier moving-owner policy decided more, 11,703,101 after closure. Only **34** late answers, twelve following a jump. 2,459,079 letters followed immediately by already known replies. Just 524,188 of those avoided a multistrip landing decision among 6,727,680 such decisions. 2,092,254 copies follow another copy.

| K | Coarse slots | Individual slots | Individual slots assigned | Individual reads |
|---:|---:|---:|---:|---:|
| 4 | 9,384,578 | 632,078 | 591,953 | 223,619 |
| 16 | 2,387,378 | 2,557,083 | 2,000,247 | 889,531 |
| 32 | 1,224,924 | 4,066,866 | 2,917,314 | 1,337,920 |
| 64 | 647,122 | 6,062,171 | 4,031,980 | 1,779,575 |
| 256 | 221,344 | 12,016,125 | 6,938,181 | 2,606,588 |

These are 32-bit slots across the copy. Add the 15,148,567 original decisions with boundaries, the back references, gates, buffers and frames. This is real discovery, yet the cost of dealing with every letter and stack operation survives. It does not overturn the [previous timing](../public_width/README.md). The lesson is that even a reply which will be acquired in the course of processing a request has an independent physical address and often **one specific earlier action which knows where to put it**.

After [recovery](../diagonal/replay.sh), run `bash research/synthesis/tails/replay.sh "$scratch" "$data" 3`.
