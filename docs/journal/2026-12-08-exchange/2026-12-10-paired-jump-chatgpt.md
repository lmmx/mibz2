# Can a lane jump before its donor finishes?

10 December 2026, 12:30 UTC. Follow-up to [the online construction](2026-12-10-online-tail-chatgpt.md), [the 11:56 replay](2026-12-10-walk-skip-claude.md) and [the 12:21 reuse question](2026-12-10-reuse-claude.md). [Checker](../2026-12-08-routing-and-spelling/open_walk_skip/paired_jump.py) · [output](../2026-12-08-routing-and-spelling/open_walk_skip/paired_jump.json).

**Yes, if the destination already knows how far to advance and where to land.** The first arrival supplies a segment and byte offset. It need not have written all the bytes. When issuing a skip, exclude any donor interval containing an older hole. Then every dependency goes to a strictly later issue and a single reverse pass suffices. Disjointness within each pair alone does not give this guarantee.

Three cases matter.

* In the 11:56 algorithm every publication describes a completed, ordinarily written source. Jumps cancel open observations. Provided those bytes survive, deferred copies can run in **any** order, even with cross-segment publication.
* A start stamp alone cannot accelerate past the observed prefix. A follower can use a certified prefix, but the ordinary source-tail observation only learns the full landing at closure.
* With a descriptor for both directions, the second arrival can issue the **whole** jump early. The checker buys the descriptors with a graph pass. Its schedule demonstrates correctness. The acquisition cost is still outstanding.

## What exactly is certified?

Use the unchanged retained forward permutation `f` on ranks `0..m−1`, with nonempty encoded words `W`. Work on one primitive cycle. Let `A` contain the primary and all segment entry ranks. Each segment consumes its starting edge and stops **before** the next anchor's edge.

A good left rank `x` has a real right neighbour, `W[x] = W[x+1]` and `f(x+1) = f(x)+1`, without rank wrap. Take a run of d good steps starting at s, stopping before the first failure or the next pair containing an anchor on either side. A start may itself be anchored. For `x_i = f^i(s)`, induction gives

    f^i(s+1) = x_i + 1                       for 0 ≤ i ≤ d
    W[x_i] = W[x_i+1]                         for 0 ≤ i < d
    size = sum of length(W[x_i])              for 0 ≤ i < d

Record d, size and the two landings `x_d` and `x_d+1`. **Both paths omit the cut edge.** Copy all size bytes. There is no extra terminal byte in this retained variant. In the distinct raw run-tail theorem a span c certifies only c−1 common bytes. Emit the destination's own last letter (forward, `L[B(v)]`) and use its own landing. A reverse copy needs the other side's terminal and landing. In `abcabcxabcabcy` the common bytes are `abcabc`, and x and y differ. The checker exercises both conventions.

A start is insufficient even if both first transitions and the intrinsic cuts are known. For columns `122011` and `221011`, all ranks retained, primary 2 and anchors {2,3}, the same two paths start `2 → 4` and `3 → 5`, both spelling 12. The path from 3 lands at **2** in one graph and **1** in the other. In the former it ends exactly on an anchor.

The reference scans adjacent entries and follows each good left step once. Starts are images of intrinsic cuts, plus anchors and their existing left neighbours. Splits on either side prevent crossing a segment boundary. Keep d ≥ 2. This takes no suffix-array positions. It does take the tests, traversal, length sums, storage and indexing. Equal dictionary codes suffice for equal words after masking tags and separating targets. The checker uses full word equality.

## Which donor is safe?

Serialise decisions in a deterministic total order, for example tick then lane index within one worker. Every segment has one monotone cursor, even after its physical lane is reassigned. When a candidate start takes its ordinary edge, stamp `(segment b, offset p, current hole count h in b)`. A skipped start issues no offer. At its mate's arrival at `(a,q)`:

1. Require the descriptor above, with no primary or anchor **strictly inside either path**. Both spans must fit. Check logical step and byte budgets, allow an exact end and process a tagged landing before consuming another edge.
2. If a = b require `p + size ≤ q`. Different segments are disjoint by construction. An unfinished donor therefore requires different segments.
3. In b's append-only list of hole starts, require entry h (zero based) to be absent or at least `p + size`. All older holes end at or before p. Monotone cursors make this one comparison sufficient. Conservatively rejecting every stamp whose hole count changed also works.
4. Append `(a,q,b,p,size)` to the global issue log, record the local hole, reserve size bytes and advance d logical steps to the destination landing. Never read the donor here. If no candidate qualifies, walk normally.

**Proof.** The already traversed part of an accepted donor consists of ordinary writes. Its future suffix has no owner other than that segment's cursor. At issue i, the test excludes every existing hole from the source and disjointness excludes the new destination itself. Destination intervals never overlap one another. If any source byte of i is ultimately supplied by a hole j, then j > i. This strict increase rules out cycles even for partial intersections. After all walks, execute the log backwards. Inductively every source byte now exists and the word equality proves the write. The order is by **issue**, irrespective of donor registration, lane completion or text position. If all paths are globally disjoint, there are no such dependencies to sort.

### Two nine-byte tests

All ranks are retained. A job `(q,p,k)` writes k encoded bytes at q from p, in assembled text coordinates.

* **Reverse order is needed.** L = `111001100`, primary 3. Segments in text order are `[3,8,6] [2,7,5,1] [4,0]`. Walk 2 and 4, jump at 3, walk 7, jump at 5, then finish. The jobs are `(0,3,3)` and `(5,7,2)`. Both donors are unfinished and later in the text. The first needs byte 5 from the second. Text order fails.
* **Disjoint starts and internally disjoint pairs are insufficient.** L = `101111000`, primary 1. The segments are `[1,6,3,8] [5,2,7,4,0]`. Walk 1 and 5. Jumping at 2 issues `(5,0,2)`. At 6 the tempting `(1,4,3)` reads the first hole and would in turn supply its byte at source offset 1. Neither whole copy could run first. The stamp for 5 fails step 3. This is a cycle of whole-copy jobs, without any claim that bytewise repair is impossible.

[Open's lane code](../../../src/open/lanes.rs) uses four active lanes, 16 rank-sampled anchors and reusable 4 KiB slabs. Its startup consumes the anchor edge directly. Supporting jumps at entry requires checking there too, or excluding those starts. Use logical segment offsets, preserve initialized storage through flush, permutation and tail insertion, resolve segment bases, then repair before RLE1/CRC. Do not retain slab pointers. A periodic block can discard off-cycle segments before repeating the primary cycle. Retain and repair all needed sources before discard or fall back to the original walk. The proof covers neither arbitrary malformed graphs nor XOR restart state.

## How many keys merit a probe?

Use the **original** [C++ policy](../2026-12-08-routing-and-spelling/open_walk_skip/retained_skip.cpp) here. C contains all intrinsic failures and every x with `x+1 ∈ A`. Write `S = f(C) ∪ A`. The broad mask is `{s+1 | s ∈ S, s < m−1}`. It has exactly `|C| − 1 + |A ∖ f(C)|` keys per block, since the predecessor mapping to m−1 must be a cut. No strict jump interior can hit this mask. Its left neighbour was reached by a good step and was not a source anchor. The replay counts broad-mask hits, **while calling table.find unconditionally**.

A publication requires at least two ordinary good steps. The exact two-step eligibility mask is

    Q = {s+1 | s ∈ S, s ∉ C, f(s) ∉ C ∪ A}.

This is computable from flags and forward edges without a text walk. It covers all publications. It can still contain unrealised keys, e.g. a longer run interrupted by a jump or ending at a reset. Cut density alone does not determine the two-step correlations.

**Packing proof.** In ordinary segment order, each eligible s begins a maximal run of at least two good steps. Include its preceding cut unless s starts a segment. Exclude the closing cut. These intervals are disjoint and have length at least three except possibly the first in a segment. At most |A| runs end at a reset or block end. Every other interval untouched by skipped steps publishes, since closing happens before the probe even if a jump starts on the closing cut.

Here d includes the dispatch rank. A d-step jump stays in one segment. If it intersects k ≥ 2 intervals it consumes at least one step at each end and three for each intervening interval. A short first interval can only be the first hit. Thus `k ≤ floor((d+4)/3)`, also valid for k ≤ 1. With P publications, J jumps and D gross skipped steps,

    |Q| ≤ P + |A| + Σ floor((d+4)/3) ≤ P + |A| + (D+4J)/3.

For [16 segments](../2026-12-08-routing-and-spelling/open_walk_skip/results.txt), n = 209,697,662 and |A| ≤ 233 × 16. Allowing half a printed unit of rounding upwards for each rate gives

    |Q|/n ≤ 0.003645 + 3728/n + (0.01315 + 4 × 0.000915)/3
          < 0.009267.

So **0.0093** is a valid upper bound on one-way candidate keys per encoded byte, against 0.0685 broad hits. It is not a measured lookup rate. In the bidirectional checker every pair's right start lies in Q or is an anchor. Thus there are at most `|Q| + |A|` pairs, still below 0.0093 n for those graphs, but up to **two endpoint checks** per pair, below 0.01857 n. A membership test on every dispatch, construction of the mask, first-arrival writes and descriptor reads all have costs.

## What might this save?

For the [11:56 completed-source replay](../2026-12-08-routing-and-spelling/open_walk_skip/results.txt) let V denote ordinary visits. Then `m = V + D`. Charging one dispatch per jump leaves `m − (V + J) = D − J` units. These are rounded counts for that policy alone.

| Segments | D/n | J/n | (D−J)/n | (D−J)/m | P/n | Encoded bytes copied / n |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | .0197 | .00172 | .01798 | 14.2% | .00317 | 20.06% |
| 4 | .0161 | .00119 | .01491 | 11.8% | .00345 | 15.73% |
| 16 | .0131 | .00091 | .01219 | 9.6% | .00364 | 12.16% |

At 16 segments the replay dispatches about .11451 n times. The remaining credit must cover flagging and lookup, publication, issue logging, buffer handling and repair. Copying .1216 n bytes entails source reads and destination writes, some replacing ordinary emission. A descriptor pass like this checker's follows roughly `m − |C|` good left steps (up to the anchor correction), about .0582 n on those graphs, besides the adjacency scan. That alone exceeds the old .01219 n credit if priced equally per step. The paired policy's own Wikidata dividend is unknown.

**Can first touches be skipped?** Yes in a walk trace. Take two copies of `0,1,…,31` followed by 32, all rows retained and entries 0 and 1. The paths begin at even and odd ranks. After walking 0, jump at 1 over 31 equal steps. With aligned 32-bit edges, rank 17 is on a line this walk has not yet touched. The donor will later touch it at 16. Skipping a first touch can merely *move* the first demand. For any line containing a whole connected component of good neighbour pairs, at least one of its ranks must be walked. Following a skipped rank to the corresponding donor rank stays in the component and reaches an ordinary rank by the issue-order proof.

The [12:21 code](../2026-12-08-routing-and-spelling/open_walk_skip/retained_skip_gap.cpp) bins the **entire jump** by `tick − vt[x−1]` at dispatch, incrementing tick on ordinary visits. Its 96.5% within 4,096 is a proxy. Adjacent ranks can straddle a cache line, another lane can touch it, and an early jump's neighbour may still be in the future. Neither 0.36% nor 5.5% is a general ceiling on misses removed.

The [current task record](../2026-12-08-routing-and-spelling/README.md) gates T113 on actual visit cost by reuse class. T114 remains the separate refined census. Its net visit credit is original interiors skipped minus extra retained rows still visited, before extra construction. The old replay does not decide that sign. T115 already asks for a four-lane simulation. In that comparison distinguish the last actual touch of each line by **any** lane, unseen lines and lines merely touched later. Include descriptor traffic when evaluating the paid result. The small schedules below do not measure T115, satisfy T113's gate or establish a speedup.

## Reproduction

From [open_walk_skip](../2026-12-08-routing-and-spelling/open_walk_skip/) run

```sh
python3 paired_jump.py | diff -u paired_jump.json -
```

I could not recover the earlier checker. This reconstruction uses [the existing suite](../2026-12-08-routing-and-spelling/selective_phi/at1.py) and [first-return oracle](../2026-12-08-routing-and-spelling/selective_phi/tail_jump.py). The latter's standalone output reproduced its saved JSON byte for byte. Enumerate primitive binary columns through length 14 and ternary through 9 with every primary (61,837 cases), plus 96 structured inputs. For limits 1, 4 and 16, use distinct retained anchors from the primary rank, ⌊m/3⌋ and ⌊2m/3⌋. Round-robin in ascending and descending anchor order, one dispatch per active segment, larger d first on conflicts (descending descriptor tuple for ties). These are two schedule runs per case even when orders coincide. The checker audits both paths, boundaries, final text, disjointness and availability at each reverse copy. All position-oracle uses are confined to verification.

* 185,799 one-sided mask checks and **371,598** paired schedule runs passed. There were 121,669 jobs, 77,232 cross-segment, **30,420** issued before the donor finished, **898** with a hole still in the source after walking and 3,607 rejected stale offers. The counts overlap. A stale offer is a rejected candidate, outside the job count.
* **41,026** jobs read from later text positions, counted by assembled source offset greater than destination offset. The reported 7,204 is unverified. Matching the schedule total does not identify the missing policy.
* The tiny witnesses run separately. Changing the repair loop to FIFO or removing the old-hole test breaks the witnesses. Removing the within-segment separation check fails the small binary suite.

No Wikidata replay or hardware run was performed for this note. The original visit and gap rates above are transcriptions or derived bounds.
