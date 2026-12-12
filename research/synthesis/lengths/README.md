# When a bit prefix already decides a match

Independent synthesis, 12 December. The [release experiment](../release/README.md) made it important to ask what can reach a worker *from compressed bits*. The [two earlier orders](../recency/README.md) turn out to give an exact answer about partial rank observations. The result permits splitting up a coded block without choosing any output phrases. It does not remove the need to acquire the remaining bits for a lossless output.

## The greatest set of matches that can be removed

Use a fixed number σ of names. There are n move events, not necessarily positive. Event i chooses by depth rᵢ in the current list, with zero the front, and replaces the chosen handle by the fresh handle i at the front. The initial list from front to back is −1 to −σ. Record the chosen handle pᵢ. Append the final unclaimed list oldest first. This is a permutation of the handles. At each i the number of smaller handles later in the permutation is σ−1−rᵢ. Everything available is earlier than all future handles. In particular, the permutation can be evaluated by picking index σ−1−rᵢ on the *oldest* end of the unused handles.

Suppose our evidence specifies any nonempty family of candidate rank vectors of this shape. The observation at i consists of the **minimum** candidate rank l and a flag for whether it is unique in value. The family need not be a Cartesian product. We want to delete a common set of pairs (i,pᵢ) satisfying

* each deleted pᵢ is known, identical over the family
* in every completion, deleting those rows and handles leaves the digits σ−1−rⱼ of the other moves unchanged.

The final unclaimed handles are never deleted. Here is the greatest such set, [executable](erase.hpp). Start at t=σ with the σ recent handles.

* If the rank is unique and l<t, take the known handle at depth l, replace it by i at front, **delete** the pair and leave t unchanged.
* Otherwise retain the instruction. If l<t expose the oldest t−l recent handles to the residual input, oldest first. Add i at front. Set t to 1+min(t,l).

After the last move expose the remainder, oldest first. The residual uses exactly the original digits on the original ordered handles with the deleted ones omitted. A newly exposed handle need not actually be used at that time. The list can be finished before evaluating any residual rank.

**Proof.** Processing from the left, a deletion can only damage an earlier retained digit, precisely if an earlier retained claim is greater than the deleted handle. Counts of smaller later handles can only decrease. Removing a feasible pair now can therefore never prevent a later deletion. More formally, before i let H be the greatest handle that has been claimed by a retained move in **any** completion, initially below −σ. All handles still available above H form one fixed recent prefix. Its size is t. They have never been claimed by a retained move and earlier deletions are common. Any new deletion must take one of these handles. The fixed handle must be above H, since the maximum is attained in at least one completion and handles are distinct. Its depth is then fixed, so a unique rank less than t is necessary. Conversely it is sufficient. If a move is retained and l<t the greatest claim is precisely the handle at depth l, since this minimum is attained. Otherwise H is unchanged. Adding the new handle gives the stated recurrence. Inductively a competing feasible deletion set is contained in the greedy set so far, hence faces at least the same earlier retained constraints. This proves greatestness, including for correlated observations.

The state transition on t alone preserves order and has successive differences zero or one. Composing intervals of evidence therefore needs only a starting image and a mask of unit differences to describe their effect on this **count**. That mask alone does not name a handle. The [small oracle](verify.cpp) independently deletes subsets and counts later smaller entries. It checks 13,839,374 subsets over 229,013 families with 2,543,336 completions, including every nonempty family of four binary instructions.

## Acquiring the evidence

Read the original coded block headers, selectors and canonical tables. On each code tree prune at the first prefix on which all leaves agree on length, the end flag and whichever other information is required. Used trees on the fixtures are complete. For a length class of ordinary symbols the remaining leaves in a cylinder are consecutive *indices* in a single sorted canonical list. They need not be consecutive symbol values. Thus the first symbol gives the minimum rank. Leaving m bits unread leaves an index displacement of exactly the unsigned m-bit suffix.

The [first census](facts.txt) starts with genuine code boundaries. Counting only the shortest observations for length and end takes 63,460,796 bits, versus 93,636,008 for full symbols. Requiring RUNA, RUNB and move distinction takes 73,083,048. Protecting the small symbols below 9 brings that to 83,577,595. Those counts exclude all headers.

The [second calculation](decode.hpp) starts from the beginning of the payload and uses no internal boundary list. The fixture loader has a full parse for checking. The acquiring function reads only the original bits from the header endpoint plus the header information and pruned dictionaries. A window of w bits may finish a code that extends beyond it whenever the tag is known. It reads as much of the trailing index as fits and leaves the rest. If the tag of the first code itself is too long, pay an overflow read to the deciding prefix. Relaunch at a change of selector and never cross the prescribed symbol budget. Window 0 reads the shortest tags one by one. A second option `add` buys a missing suffix immediately if *all* its leaves have consecutive symbol values. The first and last symbol suffice to test this. The grouped counts allow arbitrary numbers of symbols per window. They are not timings or a packing claim.

The digits supply the entire run geometry including a possible leading rank-zero event. Compute the deletion set before reading any pending suffix. Acquire those suffixes and complete just the residual. Compare with independent direct MTF, including the exit list, and verify the letter, L origin and width of every run against the separate column parser. This is an upstream test on trusted inputs. It does not test inverse BWT, malformed codebooks, delivery or checksums.

| Evidence for 431 blocks, one copy | Windows | First tag overflows | Bits read initially | Unknown ranks left | Matches deleted | Their raw mass |
|---|---:|---:|---:|---:|---:|---:|
| Smallest digit tags | 24,979,299 | — | 73,083,048 | 11,670,188 | 2,484,548 | 69,299,085 |
| Same, buy additions | 24,979,299 | — | 90,878,194 | 1,578,536 | 12,139,161 | 168,490,662 |
| 10 bits, digit tags | 10,077,487 | 43,011 | 90,028,093 | 2,170,964 | 7,871,248 | 130,616,272 |
| Same, buy additions | 10,077,487 | 43,011 | 93,101,455 | 289,762 | 13,802,877 | 186,197,300 |
| 10 bits, full symbols | 11,347,986 | 170,331 | 93,636,008 | 0 | 15,148,086 | 209,706,557 |

[All settings](report.txt) · [per block](actual.csv). The counts are distinct bits of payload inspected, excluding reinspection during a relaunch, reading a partially used machine word, table generation, bit indexing and all output work. Column `hidden` is before any addition, `affine` counts additional ranks obtainable by addition, `forced` counts ranks exactly known but retained because of earlier obstructions, and `would` counts the outstanding uncertain moves whose eventual true rank is in the then-recent prefix.

The last 534,553 missing bits in the addition case keep 1,345,209 rank instructions alive, including 1,055,447 already exact. A separate residual decoder has to pay for those effects. The more promising economic question is whether a single table entry can assemble a run of instructions and apply the trailing displacement off the scanner dependency chain. Greedy windows at 10 bits alone remove only 11.2% of launches compared to the unrestricted whole-symbol control. The actual shipped pack also caps multiplicity. Its exact comparison needs a native reader.

Reproduce with `bash research/synthesis/lengths/replay.sh "$w"` after preparing an absolute scratch directory by the [fixture script](../diagonal/replay.sh). GNU C++ 14 on this VM, C++17, BMI2, AVX2, POPCNT.
