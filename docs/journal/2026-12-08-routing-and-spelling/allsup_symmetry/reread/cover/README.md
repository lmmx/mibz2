# One header per seven successor entries

A finite use of the separation and covering viewpoint of Allsup, Definitions 7.2.1–2 and the packing argument of Proposition 7.2.3, printed pages 99–102. The proposition concerns external subgroups of nonstandard symmetric groups. The encoder, cost formula and measurements here are independent finite work.

The group used here permutes destination ranks within each fixed high-address bucket. It acts on the left of the wired successor permutation, preserving the source's emitted code. Two graphs with identical code arrays are in the same orbit exactly when every source's target has the same bucket in both. Necessity is immediate. For sufficiency map each first target to its corresponding second target. As both successor lists are bijective this gives one permutation preserving all buckets. Equivalently, sort each bucket's targets by source to choose a canonical representative. No sort is run in the encoder. Low address bits uniquely identify the actual target in its bucket.

## Layout

Give rank r physical slot y = r + floor(r/7). Every group of eight 16-bit slots contains seven low entries and one shared header. Thus **both** ordinary loads, at y and y OR 7, are known at dispatch. They lie in the same 16-byte group and the same aligned 64-byte line. No division or rank directory is needed on the walk. Formation of the physical target address is a wiring cost.

Let s be the bit width of the largest physical slot used for a rank. Form E = (code << s) OR physical_target and require E < 2³¹ and s ≥ 15. The high key E >> 15 contains the emitted code and the destination bucket. The 15-bit residue E AND 32767 identifies a target within its bucket. For each group, select the most frequent high key, breaking ties by the first rank. An ordinary entry is the residue alone. Combine that entry with the header shifted by 15 to restore E. For an escape set bit 15 and use the remaining 15 bits as a direct subscript into an array of full 32-bit entries. No bitmap rank query is hidden. Force each of the 16 anchor ranks into this array and toggle bit 31 only there.

Before forcing anchors, a group of size n with highest key frequency c requires exactly n−c exceptions for this format. A single header can cover only one class. Choosing its largest class attains that bound. Anchors can add at most 16 entries per block. The checker retains the pre-anchor mode. A production version needs a fallback or a replay when the address or code cannot fit, when a 32,769th escape would be required, or when temporary staging overflows.

## Six admitted graphs

[cover.cpp](cover.cpp) takes the validated little-endian dumps from the Rust Open export. Build with g++ -std=c++17 -O3 and assertions enabled. Run the executable with the dump directory as its only argument. The result is [cover.csv](cover.csv). Each issued successor and its tag are checked against the original, including rejected groups and probe reads. Reassembling the anchor segments must recover the full encoded stream on the six single cycles.

* Resident payload is 2,133,532 bytes versus 3,581,564 bytes, summed over blocks. The group array includes padding to the next line for placing the side array. The latter is charged at four bytes per escape. Allocator capacity and construction scratch are separate.
* Of 895,391 entries, 21,598 must escape for this key partition and 21,687 escape after forcing anchors. Over 896,175 issues, 21,896 need a dependent side lookup. Main and side access for tag installation and restoration are also charged in the cache replay.
* Cold per block, 1,024 sets × 4 ways × 64 bytes, LRU, line-aligned main then side storage. Edge-only fills decrease from 332,819 to 166,834, including 7,095 fills for escapes. This does not model dictionary, slabs, overlap, branches, build or hardware.

## Formation and limits

The test separately creates the oracle's complete packed E array. The encoder accepts streamed disjoint spans in arbitrary order. A full group can be formed from seven values while wiring, without rereading any edge. Only split groups use a temporary zeroed 16-bit index per group and a pool of pending values and counts. Recycle a pending slot when all members arrive, which is safe because later spans never revisit a completed group. The temporary index costs 255,832 bytes summed over the six blocks. Each pending slot costs 32 bytes, plus recycling metadata. At most twice the number of input bands can straddle groups, and the number of pending groups never exceeds the total number of groups.

The dumps do not encode band order. Reverse maximal equal-code spans provide one **synthetic** arrival order. The resulting number of live partial groups and ordering of the escape table need remeasurement at real wiring. The checker is a correctness and footprint experiment. A production comparison must pay for per-target slot conversion, formation, staging, guard and fallback, extra loads, tag handling and control. Test the combined walk and wiring against unchanged four-lane Open on the same blocks before inferring any gain.
