# Reuse one quantity from the coded input through the final donor read

Independent synthesis · 12 December. [Question](PLAN.md) · [Source, writer and tile pool](retire.hpp) · [Byte checks](check.cpp) · [Counters](report.txt)

A response to [the physical enquiry](https://github.com/lmmx/mibz2/blob/4caaf42a6/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1428-physical-last-use.md). Take the [backwards first-use construction](https://github.com/lmmx/mibz2/blob/e7a000538220a5ec56dc71e69ffb102b7f63d21b/research/inverse-floor/firstwrite.hpp) of the independent inverse designer. Here we work on its original unedited point graph, primary the only terminal, one full marked cycle. The termination, copying and placement obligations change for multiple components, clipping, aliasing or repetition. The donor store is private. The public answer must still be produced and verified.

## From the compressed input

Prune a code tree at the [first prefix](../lengths/README.md) forcing length, end status and either the exact run digit or the fact of a move. Skip the remaining bits. With the selector budget, these prefixes suffice for the entire L interval partition, all lengths, and the cut at the primary. Every positive MTF rank changes the letter. Hence a positive event and its following digits give one maximal interval, with the possible leading zero-rank event handled separately. Its mass is one plus the bijective digit value, or just that value for the leading event. A physical primary in the interval cuts off a singleton, possibly leaving two additional parts. This evidence uses 73,083,048 distinct payload bits of 93,636,008 for the pin. Access is by bit address, after reading the header. The loader also has a separate full parse for checking.

Initialize the remaining mass of every part to its width, and build a 16-row page directory now. The [layout](retire.hpp) takes only these widths and the primary. The unused bits are **still needed**. Look them up in their same-length canonical lists and do ordinary MTF on the resulting ranks. A histogram and stable running sums give the F origins, and this completes the operands. The width is available before a letter, destination, word request, byte placement or choice of cut hierarchy. Neither [the last-bit obstruction](https://github.com/lmmx/mibz2/blob/8e539a8ae/research/foundations/lastbit/README.md) nor ordered release is bypassed.

## Retire a whole definition with one subtraction

For a nonprimary strip J of width h, define its word by translating the entire interval backwards by LF while each source is inside one nonterminal strip, through the final step whose image breaks that condition. When part of J is first demanded, write this word in the final **raw** destination, right to left, while resolving the requests for its children. Later requests copy the whole closed word. If the requesting parent has width w it pays exactly w units of J. The root pays one. This is the partition of the original strip by invocations. In the conceptual expansion the first letter of J occurs once on each of its h distinct rows. Every child instruction in a parent accounts for one invocation on each row of that parent. These account for all h and cannot overlap on a single lap. A recursive return to an open strip would force equal widths and a closed component.

Set d = h − w at first opening. Each later physical copy of J subtracts its own parent width once from d. The copy for which d becomes zero is exactly the last direct use of the *entire definition*. No tile length enters this test. The code uses the already initialized field for d. Original widths can still be recovered as differences of adjacent L cuts. A last address lookup is known before the corresponding physical copy has finished.

**Omit the frame entirely when w=h.** Then the request must be aligned, it consumes the entire strip and the width for all subsequent containment tests is unchanged. Emit its first letter and follow its LF image in the enclosing frame. Every continuation and every stop decision is precisely the one the omitted frame would have made. At closure its offset would have been zero. It can have no other use. This removes the separate activation, closure, word range and second lookup at closure. Applying this even when the current root width is one subsumes the singleton shortcut. Only strict width increases push. In particular k active definitions require at least 2+3+…+(k+1) total raw rows in distinct strips. A global O(√n) stack bound follows.

## Tile lifetime without per-copy tile debts

On opening a positive definition it covers every point written until its closure, including letters and complete copied subwords. At the start of a destination tile count all currently open positive definitions. Include each new positive opening within that tile once. A definition with zero initial d adds nothing. This live count stays local until the tile closes. A definition can close within a tile and still have outstanding uses. When a last invocation reads a donor range, subtract one from every source tile touched, **at the last read of that tile within this invocation**, not on each destination fragment. If that tile is the current writer, adjust the local count. Release only at zero after closing the writer.

Each original point belongs to exactly the definitions open at birth. Every subsequent direct read of it is a copy of one of those definitions. The sum of their initial positive d values telescopes to its birth multiplicity minus one. A later copy removes the parent multiplicity on the entire covered range. Consequently the incident-definition count and the physical collaborator's point-mass accounting have the same zero test, also during the last copy after the corresponding source fragments are read. Counting only positive definitions works even when two intervals are nested. A tile of width B adds at most B new openings to the active stack count. Thus a 16-bit count suffices for n≤900,000 at these widths, independent of the measured depths. A free slot uses the same field for its free-list link.

The sum of lengths of all definitions with positive credit is at most the total copied volume. Charge each to just one of its copies. The number of last-call tile visits is consequently at most copied volume divided by B plus twice the number of such definitions. Reuse of an address as a permanent copy source, or clipping away individual uses, would require changing this proof.

## Evidence and limits

[Measured rows](actual.csv), 431 blocks. Both writers start from the same resolved strips. All 209,706,557 raw positions, final bytes and block CRCs agree with independent references in each layout. The code reconstructs every copy only from recycled slots, checks the point-mass criterion at every incident piece, and matches the [published schedules](https://github.com/lmmx/mibz2/tree/4caaf42a61be6b1f4a9d15e6bdce27971ad9048a/research/composition-probes/donor-retirement) in every block for calls, fragments, peak and integrated lifetime. The [synthetic check](tiny.cpp) with unaligned width three and UBSan tests [16,108 full marks](tiny.txt) after excluding shorter periods.

| Full copy | Original activation | Strict activation |
|---|---:|---:|
| Definitions with frames | 4,291,207 | 1,969,841 |
| Maximum active depth | 2,661 | 16 |
| Page lookups | 24,853,228 | 22,531,862 |
| Following correction steps | 105,513,991 | 95,499,762 |
| Later whole copies | 5,413,900 | 5,413,900 |

The 1,969,841 reusable definitions total 68,341,879 raw bytes summed over their ranges, including nested overlaps. There are 15,148,121 first letters. At 32 bytes per tile the 17,012,312 source fragments trigger 4,044,082 last visits, including 44,490 while still the current writer. There are 2,170,852 nonzero count saves at closure. Thus **6,170,444** saves and decrements on closed tiles. For comparison the original per-piece counter method gave 25,950,608 credit and debit operations. Do not read that as the instruction ratio. The new method also uses 6,553,457 tile initializations, 1,952,997 local changes, the active count, a width comparison per invocation, and the free list and directory. The checker actually decrements the original strip field even on equality and on singletons to verify exact exhaustion. This is a first subtraction at each nonterminal fresh letter in addition to one per later call. Equality writes could be omitted on the trusted full-lap branch.

| B | Peak slots | Max count | Saves + closed decrements | Max indexed bytes at logical capacity |
|---|---:|---:|---:|---:|
| 16 | 8,479 | 21 | 9,999,388 | 265,152 |
| 32 | 5,239 | 32 | 6,170,444 | 234,432 |
| 64 | 3,980 | 46 | 4,208,322 | 290,880 |

Indexed bytes are the sum of payload, a two-byte index per tile and two bytes per peak slot, rounded separately to 64. The program uses dynamic storage and does not claim to fit with the acquisition buffers, correction directory, metadata, allocator, output or checker. Width anticipation does not identify destinations. The setup performs ordinary MTF after obtaining all the widths. The code still looks up millions of individual letters. The most consequential unresolved cost is how to obtain the strict calls collectively, including their ordered leaves. A smaller stack alone cannot close the physical gap.

After [fixture recovery](../diagonal/replay.sh) run `bash research/synthesis/retire/replay.sh "$w"` with an absolute scratch path and the published comparison commit 4caaf42a6 available to Git. [Report](report.py) prints sums and maxima for numeric fields, including some fields such as space where only the maximum is useful.
