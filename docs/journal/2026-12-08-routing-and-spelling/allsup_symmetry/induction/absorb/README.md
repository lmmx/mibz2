# Can Open omit a child's rule store from birth?

10 December 2026 · [233-block counts](summary.csv) · [per block](blocks.csv) · [trace and replay](REPLAY.md)

**One pending short payload can omit 1,557 of 1,647,746 rule stores (0.0945%).** For a stricter fusion that keeps just the two input handles and writes the absorbing parent immediately, the count is **1,550**. Both keep the shipped node, parent, dictionary and walk formats. No evidence of a time saving. This is a trace check only.

[The six-block result](../../../../2026-12-08-exchange/2026-12-10-absorb-claude.md) reproduces, including rule 378. The independent stock Rust event stream projected to [the earlier classifier](absorb.py) matches [results.txt](results.txt) byte for byte on those six. The extra observation here is the order of **all** steps, including empty operands, actual node lifetimes and the 16 bytes written for each rule.

## Scope and disjoint counts

I checked [#2310](https://github.com/lmmx/mibz2/pull/2310) first. Its V10 [selective constructor](../../../../../../research/decoder-composition/demand-driven/src/v10_selective_open.rs) used a lazy sentinel for narrow intervals and chased tiles at decode time. Its timing stop stands. Here every output word is still ready before the walk. We change only whether one intermediate rule must be stored on the way to constructing its parent. This is also different from [merging duplicate spellings in Cells](../../../../../../research/synthesis/cells-equal-word-join-avoidance/README.md). We follow identities, even for equal bytes.

There are 2,668,970 tail steps and 1,647,746 nonempty joins. A band use is any nonzero rule handle presented for dictionary coding, even on a cache hit. Count every occurrence in either operand of a nonempty join. Literals have no rule store. The following rows partition all rule births, with band use taking precedence.

| Eventual use of the rule | All 233 | Six |
|---|---:|---:|
| At least one band use | 273,078 | 9,473 |
| No band, multiple operand uses | 204,703 | 6,277 |
| No band, one use in a long parent | 415,660 | 10,913 |
| No band, one short parent, later than next join | **752,748** | **20,517** |
| No band, one short parent, next nonempty join | **1,557** | **40** |
| No use | 0 | 0 |
| **Total** | **1,647,746** | **47,220** |

In [Open's endpoint code](../../../../../../src/open/endpoint.rs) a short parent stores its ordered bytes and length directly. The limit is **15** bytes before adding the retained byte. At 16 the record stores two child IDs, length and a memo field. It must be able to fetch those children. The 754,305 one-use short-parent edges feed 662,181 different parents. Some parents take two such children. They are opportunities in hindsight.

The 752,748 later cases have a mean of **1,055.28 intervening nonempty joins** (1,306.996 on six). The earlier classifier sums the difference of join indices, which includes the consuming join. There is a still broader dead-storage count of 870,046 rules without a band reference or a direct long-parent pointer. This includes multiply used inputs. Reclaiming these after their last read would leave their original stores paid.

## Which stores can actually be omitted?

The [replay](check.cpp) makes its choices from the event prefix. It compares the result with future uses only after the choices are fixed. These are separate policies. Their savings cannot be added.

| Policy with original node fields | Candidates tried | Stores omitted | Six omitted |
|---|---:|---:|---:|
| Keep the two operands until the next tail step, commit parent | 1,237,633 | 389 | 8 |
| Keep them until the next nonempty join, commit parent | 1,236,514 | 1,550 | 40 |
| Keep one short payload until the next nonempty join, allow forwarding | 1,238,012 | 1,557 | 40 |

**Why this works.** An ordinary birth puts a fresh ID on one live node. Keep the inputs or the short value pending and leave its rule slot unwritten. Either input can be the child. At consumption require that the node's old word dies on this operation. For the first tail that means width x ≤ width y, for the second width y ≤ width x. At equality both old words die. On a strict win the wider tail keeps its word, so flush it before sharing. An empty operand can pass an ID through unchanged. Follow a unique transfer, flush before a fork. On any other incompatible use, displacement or end of elimination, write the pending rule before it is needed.

For a consuming short join the original bytes can be concatenated in operand order and checked against the stock parent. There is no later reference to the child. For immediate parent storage this avoids even building a standalone child payload. For forwarding, let a short result become the next pending value. This handles seven overlaps. Of the 392 adjacent-step opportunities only 389 disjoint pairs can be taken. The analogous next-join counts are 1,557 and 1,550. The check verifies both immediate-commit counts by an independent earliest-finish interval selection. It also verifies every referenced long child and every band root still has storage. The original ID numbering is preserved, so the dictionary keys and the walk remain unchanged. Skipped slots can remain address holes. No reduction in allocated space is claimed.

**A bound on waiting longer.** Next-join consumption is a policy choice. Even giving one pending slot perfect knowledge of the future and permitting it to wait across unrelated joins, immediate parent commitment allows at most **20,094** disjoint birth-to-use intervals (1.22%). For each eligible child take its closed interval of join indices. An absorbing parent cannot also be deferred. Greedily take the earliest finishing interval starting strictly after the last accepted end. Replacing the first interval of an optimum by this one cannot delay any later choice. Iteration proves optimality. Simultaneously keeping all eligible values across their gaps would require up to 1,621 live values in the trace. The bound concerns a single pending slot with immediate parent commitment.

## Example from block 0

At tail step 196, nodes 3368 and 3367 have widths 816 and 815. Open joins literals 48 and 120 (literal IDs are byte plus one). Rule 378 spells `/w` and sits on node 3367. Step 197 makes no new rule. At step 198 the widths are 815 and 820. Node 3367 loses its old word and rule 379 spells `/ww` from 378 and literal 120. Rule 378 has no other operand use and no band use. Construct 379 directly from the three literal bytes and length 3. Later reads of 379 see the original record. This explains how the two joins can be consecutive even though the tail steps are not. The checker also prints a truly consecutive pair, rules 4425 and 4426 at steps 7,116 and 7,117. The latter fills all 15 bytes.

## Separate sensitivity to temporary node encoding

Exclude the following from the preceding answer. These two trace controls **change transient node contents**. They leave the size of the node alone and never add a rule in a side array. Neither keeps the child entirely outside the node arena. Both still use ordinary immediate parent records.

* **Two bytes in the existing word field.** Bit 21 is free in an ordinary ID. Set it as a marker. Put the two literal bytes in bits 0–15 and the original ID in bits 16–20 and 22–31. Decline IDs above 32,767. This fits every observed two-byte birth. It avoids 253,470 separate stores in 241,597 absorbing parents. For example, block 0 rule 274 at step 32 carries bytes `5d 7d` until step 3,427, when rule 2354 consumes it on the right and writes `22 5d 7d 5d 7d`. A short-lived register would not usually bridge that interval.
* **Two or three bytes, borrowing width bits.** On certified nonspiral blocks widths fit in 16 bits. Keep the original ID in the upper 16 width bits, and the existing length grade plus marker and two raw bytes or three 7-bit bytes in the word field. Reject unsupported payloads or IDs. Require a parent of length 4–15, so it is written immediately. This avoids 292,896 separate records in 262,367 parents. The 137,910 two-to-three edges are excluded from this count. This policy changes width reads as well as word reads.

The token controls must materialise before duplication, a long reference or a surviving use, and restore ordinary fields before bottom assignment. They require new tests, packing and fallback work. These are counts of stores that could be omitted, with no instruction or performance credit. No constructor, packed writer or walk modification was made.
