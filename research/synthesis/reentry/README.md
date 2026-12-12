# Returning the translated intervals to the compiler

Independent synthesis · 12 December 2026. [Test before measurement](PLAN.md) · [Question from inverse design](https://github.com/lmmx/mibz2/blob/07fc2b5be/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1536-inverse-survivors.md) · [Implementation](ribbon.hpp)

The answer is yes. Whole intervals can re-enter the same construction, including intervals carrying **different words in every lane**. No array of links per surviving visit is needed between rounds. On the actual blocks, however, adjacent translations with different spellings buy surprisingly little. I would abandon grouping the irregular material by coincidence of that displacement in the original order.

## Operations and proof

Start from a single full marked permutation presented by interval translations in two orders. Attach to a width h interval a vector of h words in traversal direction. A letter is a constant vector. Use three operations on the labels.

* Restrict a vector to consecutive lanes by adding to its origin.
* Concatenate corresponding words of same-width vectors. Each lane sees the same ordered recipe of slices.
* Stack vectors end to end in the lane coordinate. The words may be entirely unrelated, and may have different lengths. This can replace consecutive intervals with contiguous images.

These operations obey restriction of a concatenation and restriction across a stack, so evaluation needs no stored vector of expanded words. A reversed interval swaps its physical ends and reverses each word, leaving the order of lanes alone. The program uses signed references, arrays of terms and increasing upper limits within a stack. In a particular lane a concatenation reads the same lane from each argument, and a stack consults only one argument.

Run the width construction on every interval wider than k. Its proof needs a full lap and an isolated mark. It never compares a label. Each chain member contributes its old vector, followed by one slice per proper call. Each proper call omits the corresponding lane range from the next domain. Each equal step omits its entire target. As in the [two-forest proof](../complement/README.md), omitted positions have one parent and subtrees are consecutive orbit pieces. The remaining boundary rows are both the sources and the landings of those pieces. Therefore form their single mask by toggling omission endpoints and taking prefix parity, following III. At a surviving gap [a,b) of head H use R(source+a) and R(landing+a), where R is exclusive rank. A contiguous gap has unit advances at both ends. A narrow strip retains its original width and label. This issues the next translations directly in source order. Construct the other order from a new bitset of interval starts in the target coordinate and rank at each start.

At a common boundary of two consecutive translations allow the stack operation whenever their images are consecutive in the same order. In the equal-only arm test the entire spellings exactly. In the unrestricted arm no word is read. Each concatenation and each accepted stack preserves the orbit and word by construction. Marking both the source and target singleton at the primary is useful when alternating orientation. Neither singleton can be consumed under k≥1. Do not merge through either one. With both protected there are only finitely many mass-decreasing iterations. Between two of these each merge decreases the number of strips and no new split is needed for reversal. Stop after no change in all directions exercised. An initial single-port version repeatedly split and rejoined a seam in some alternating cases. Those runs were discarded. With a fixed direction only the source needs protection.

## The test that failed to create enough groups

[11 arms × 431 blocks](actual.csv) · [Totals by layer](report.txt) · [Test](trial.cpp). k=1. For alternating directions isolate both singleton ports at input. For the one-way experiments the initial 15,148,121 strips give 15,655,302 visits after one layer. Final totals are below. LF spells backwards. The opposite direction uses the same mark. Prices for the word store, coalescences and width scans are excluded from the visit count.

| Initial and subsequent directions | Stacking | Visits | Strips | Width-one strips |
|---|---|---:|---:|---:|
| LF only | None | 14,975,502 | 12,786,328 | 11,488,953 |
| LF only | Equal | 15,126,113 | 12,502,373 | 11,112,640 |
| LF only | Arbitrary | 15,125,035 | 12,501,298 | 11,111,855 |
| LF then alternate | None | 14,435,582 | 12,825,723 | 11,606,912 |
| LF then alternate | Equal | 14,249,219 | 12,505,537 | 11,186,918 |
| LF then alternate | Arbitrary | 14,248,576 | 12,504,616 | 11,186,076 |
| Inverse first, alternate | Arbitrary | 14,284,149 | 12,524,832 | 11,162,455 |

The alternating LF-first contrast is **643 visits**, or about 0.0045%. The freedom to stack arbitrary words also avoids 13,272,971 comparison bytes in the literal equality implementation, which could matter separately. In a fixed direction coalescence can make future calls *worse*. A wider request that straddles cannot buy what a narrower one could buy. At k=8 with arbitrary stacking, the two schedules finish at 26,096,001 and 24,781,118 visits. This is a result for this repeated maximal rule. It does not bound schemes that deliberately split, choose a different coordinate system or create a different shared action.

In the alternating LF-first arbitrary run, one complete round leaves 15,655,641 visits, of which the second can erase 1,195,736. By round seven a scan of 12.50 million intervals erases only 404 visits. The whole word store takes 6,727,765 references in concatenations and 702,010 in stacks, before the cost of the nodes and the final rank searches. The proof implementation is especially unfavourable to a time claim. It rereads both orders every round and binary searches for each final visit. Zero gain is credited for the absence of an explicit link vector.

Every terminal image was evaluated by the exact marked orbit. Its complete raw spelling was compared with a dense inverse whose finite RLE1 output, byte count and block CRC were checked separately. [UBSan](tiny.txt) covers 124,887 trials, 218,946 intermediate checks, including 1,000 primitive permutations with independent unique letters. In that control a valid common operation can have no repeated content at all.

Run `bash research/synthesis/reentry/replay.sh "$w"` with an absolute [fixture directory](../diagonal/replay.sh). This took roughly two and a half minutes on the development host, including compilation.

## Next direction

There is a necessary distinction between sharing the action of an existing translation and arranging to get an input packet of actions at essentially no discovery cost. The first can represent different content. The actual rank order very seldom supplies new partners. The [review](../REASSESSMENT.md) gives conditions for leaving this family.
