# When routing can also spell

Follow-up to [the service threshold](three.md) and [the delivery test](delivery.md). This gives an actual solution on the pin with the original line identities, two bits discarded by addressing, no second view and no mask instruction between dependent loads. It also locates a constructive dependence between nominally independent spelling choices.

## A choice available to the constructor

Mark selected ranks, ensuring a gap of one to three in raw message order. At rank x the answer is a length d, the next d letters, and the next selected address. Assign each answer to a slot of line floor(x/16), pointing incoming answers at the new slot. Inside one such line, group requests by increasing d and then by their d-letter spelling. Number the t distinct groups. Within each group the spelling is invariant under an arbitrary permutation of **slot assignments**, provided all incoming pointers follow that choice.

Every outgoing pointer names a distinct target. Put these pointers in order by their target's final numerical slot address. A group of s pointers thus carries a digit of radix s!, obtained by ranking the permutation seen in the group. Take the product over the groups. The decoder gets floor(log2(product)) additional bits from the original line alone. Altering the slot assignment also alters the value of a pointer in a preceding line. These freedoms do **not** amount to independent information channels until that coupling is resolved.

Here is an exact small example of the extra capacity. All 16 slots are needed. The two high bits of each can survive inside the current line while an x86 address discards them. Of those 32 bits reserve five for this convention. One bit distinguishes full lines. One specifies two groups. There are 15 possible cuts and six possible ordered pairs of lengths from 1 through 3. Seven bits specify both. Eighteen remain. Even the most balanced group sizes give at least 8! squared possibilities, over 30 bits. The 18 and 30 together cover **two arbitrary triples**. No prescribed character dictionary or external mode load is needed.

## Ordering the orders

Permutations act only within fixed slot ranges for individual groups. If two target addresses refer to different ranges, their relative order is fixed, even if neither address is final. If two point into the same range, the source group may have to wait until that range has its final order. Use an edge for this latter event. Singleton groups and groups whose residual information already fits can take a canonical order. Remove resolved groups in topological order and choose the required permutation of the now comparable targets. Every comparison made so far remains true. This is a sufficient condition. A cycle here demonstrates a limit of that procedure. It need not rule out a simultaneous solution.

On the [first screen](factor.txt) of 38,518 troublesome original lines there are 114,288 groups and 25,135 repeated-target events. Only 19 groups remain after topological removal. Using just the target line, regarding ties as indistinguishable, loses a disproportionate number of bits. Among the 19,253 two-group lines this gives too little permission in 17,051 cases with the direct literals. With full comparisons all of them fit. Across all t there were still 10,228 capacity failures with raw group literals, even ignoring the cycles. Tighter alphabet ranks in the screen did too little to warrant that complication.

## Local changes to the observations

Use the [direct and repeated-suffix codes](carrier.hpp) first, then the permutation convention. For t greater than two the lengths are still nondecreasing. Send t and a joint rank for a positive composition of k into t sizes and a nondecreasing length vector. Remove the longest shared prefix of the partially known triples, store it once and then each group's remaining bytes. Pay for the prefix width. The digit carried by pointer order is the overflow beyond the fixed spare fields. For incompletely occupied lines also use the low thirty bits of the vacant slots.

If the line still fails, shorten one step and mark the corresponding new start in its old gap. A change from d to e adds a step of length d − e. If necessary try two changes. Then try retaining up to two spelling classes and clipping all others, or clipping to their common prefix. In the limiting case try singletons. Sweeps only add selected rows and no old gap is touched by two different requests. After settling capacities repair unresolved order dependence by requiring a line to fit without its extra permutation bits. Repeat if the destination has changed. Full selection can in principle still overflow this address format. No all-input sufficiency claim follows.

Nineteen residual lines on the first pass were single-letter runs with very small alphabet spans. A line of 16 weakly increasing bytes from a given 11-value interval has C(26,16) = 5,311,735 possibilities. Shorter lists can pad with their final value. Eight unused leading patterns give 27 bits, enough for 25 such intervals and the list itself. The original trial using only 24 consecutive bins [missed one line](firstbin/saving.log) with bytes 32, 33 and 34. The spare overlapping bin starts at ASCII space. This extension is exploratory and derived from the failure.

The [corrected repair](saving.txt) adds 27,315 starts over CM13, compared with [63,467](tight.txt) without the two-class tactic. At most four sweeps and eight levels of permission on this pin. Seventeen requests for repair of a cyclic dependency. All pass. The resulting rank mask is an **explicit grant** of 26,213,421 B per copy. Constructing it here uses the exact marked lap and earlier expensive selector. No chronological labels are sent to the final compiler.

## What the program actually does

[Binder and code](reorder.hpp). Given L, the primary, the mask and ordinary metadata, construct Ψ by stable counting. For a selected x, inspect its next three images y, reading L[y]. The first marked image determines the length. All three letters provide the possible prefix. Choose types, perform the topological allocation, finally write pointers to their recoded slots. The consumer receives the lines, start, raw length and standard integrity information. The [x86-64 receiver](reorder.cpp) uses addr32 on the previous word, spells from that same line, performs expansion, checks the block CRC and reads every output byte in the reference fold. A [second implementation in safe Rust](permread.rs) explicitly reconstructs permutation ranks by erasing items from a sorted list, checks every raw and decoded byte, block and stream CRCs, length, cycle and fold across all twelve streams.

| One copy | Count |
|---|---:|
| Address steps | 71,778,529 |
| Common / ordinary mixed / singleton-bin visits | 66,074,456 / 5,146,199 / 1,227 |
| Permutation lines / visits | 35,310 / 556,647 |
| Overflow bits supplied by pointer order | 815,608 |
| Active lines / bytes | 6,717,577 / 429,924,928 |
| Dense bytes including lengths and starts | 838,836,792 |
| Modeled L1 / L2 misses | 40,459,882 / 17,360,301 |

[Receipt](reorder.txt), [independent receipt](permread.log). The table hash is 9ba70ae13879937e66db19905791cf23be81731e040f24745bbc7db8f8d4e1c7 including framing. The instrumented VM compiler after the grant took 4.266 s, emitter including block checks 2.357 s and reader 13.83 ms for one copy. Pre-registering and timing a full physical decoder on the strength of the service vector alone would be untenable.

In the earlier ten-chain conditional service model, ×4 costs 4,109,761,584 cycles in aggregate or 83.787188 ms. The ordered reader now needs **11 bytes per cycle** in whole units. At 10 the last ten jobs certificate requires at least 411,471,159 cycles on one clock. At 11 a reverse schedule with exchanges within distance two gives 411,428,117 cycles with no waits and two loans per worker, leaving just 3,283 cycles. [Independent event verification](reorder_verify.txt). The real evaluator issues much more than a load per step. No claim these other instructions can all overlap, or that physical cache residence attains the prices.

For inverse design the useful lesson is the coupling. An operand allegedly needed by a spelling computation can reside in a routing **choice**, with no additional physical line. The price can appear instead as a precedence constraint on which choice can be made first.

## Reproduce

After [delivery](delivery.md), on the same Linux x86-64 platform and pinned input, with several GiB of free scratch space.

```sh
./factor.sh && python3 factor.py
./shorten.sh && python3 shorten.py
./tight.sh
./reorder.sh && python3 reorder.py
python3 verify_reverse.py reorder_dispatch.tsv
./permread.sh
```
