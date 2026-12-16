# Executing the return word carried by an OSF edge

A research continuation of [the worker-survival investigation](../README.md)
under `decoder-composition--worker-survival-safe-stack`, PR #3499.
[Protocol](PROTOCOL.md) · [attempt log](LOG.md) · [replay](REPLAY.md) · [raw](raw/).
The library is 0.5.31 at `36f630fede3cc69cb7c5995becd1f69a59a372b8`.
The historical alignment cell uses the old library and harness separately.

## What changes

A retained-rank edge has to transport a word through the permutation,
the cutting sentinels, the segment pages and the final spelling pass.
A literal already fits in that field. Can all its other values be
instructions for the last writer? Avoid the split inline/LONG book, the
length vector, deduplication and the separate interpretation of long
slots. Keep every stage that provides the field, verifies it, spells it
and returns the final allocation in the price.

| Arm | Representation at the OSF boundary |
| --- | --- |
| S | Unmodified stock decoder |
| W | Stock with #3481 W_SPELL_V4 from #3499, the collective spelling control |
| A | Literal or executable eight-byte-unit address of a length-prefixed word |
| B | Ordered formation and register-cached reduction from #3499, then a compact ordinal for a single four-byte descriptor |
| C | B with 12-bit projected tape and evacuation of only unread pages |

The [geometry oracle](geometry.py) counted 8,775,312 retained visits
across the 82 Open blocks in the first four Wikidata windows. Of those,
7,126,635 were byte literals. The nonliteral visits collectively represent
66,672,635 pre-RLE1 bytes. With the final letter included, eight-byte
alignment costs 4,915,808 bytes including 64 bytes of tail room per block,
1.0230 times stock logical book bytes. That number measures occupied
prefixes, not worker allocations. A, B and C each reserve up to 128 KiB of
address arena in a worker, including the B/C 16 KiB descriptor prefix.
Old vectors can remain live after a fallback. Allocation, RSS and faults
have separate ledgers.

**A.** For live prefix length w > 0, record the extra length w and the
w prefix bytes followed by the band's final letter. Encode `256 + offset/8`
in the edge. A code below 256 is its own byte. Equal words may be copied
more than once. No intermediate word from the reduction survives the
seal merely to keep an address stable. [Seal](seal.rs) and [spelling](spell.rs).

**B.** A code above 255 indexes a packed descriptor. Word bodies are even
aligned. In a bounded 128 KiB arena an even offset divided by two fits in
16 bits, leaving 16 bits for the extra length. The descriptor load gives
both facts together. A guarded 64-byte copy covers the common range and
a bounded exact copy covers other lengths. This is a joint test with
ordered induction. A to B is not an isolated estimate of the cost of
indirection. [Staging](address.py).

**C.** At most 3,140 nonliteral records were required by a training block.
With 256 literal codes that fits in 12 bits. For a group of 16 codes,
write an already usable 16-byte literal projection and a single 64-bit
integer holding their high digits, one four-bit digit at each position.
Fold each digit onto its low bit with shifts by one and two. The
`0x1111111111111111` selection is immune to neighboring digits because
only the four bits starting at each retained position contribute. A
nonzero digit both identifies an expansion and supplies the missing high
part of its ordinal. Walk the set bits in order, overwrite each exception
and restore the displaced projection. A short final group masks all
digits beyond the certified prefix. [Projection](project.rs) and
[exhaustive packing tests](project_tests.rs).

## Commit and fallback

The constructor checks the code against both the packed-edge sentinel
and the tour alphabet. C also rejects a 3,841st nonliteral record. Any
oversized length, exhausted address space or unequal weighted output
length clears the provisional book and band list. The live nodes and
FlatSlice tape are intact, so the stock seal can still execute. A failed
FlatSlice construction takes the existing wider fallback.

The successful tour covers all m rows exactly once, in a single segment
cycle through the marked row. Thus the multiplicity-weighted length
checked at construction is also the total expansion of the trajectory.
Until the output reaches the tape, even speculative copies fit below
the protected boundary. A page which cannot finish there is restarted
at its saved output offset. A and B copy all pages into dead links.
C traverses just the unread suffix, preserving page indices. With
m ≥ 65,536 there are at most `floor(m/256) + 98` pages, at most 128
u32 slots apiece, so the tape always fits after this commitment.
If the tour certificate fails, the links have been restored and a bounded
marked walk with the stock period repeat handles shorter cycles.
Periodic doubled training prefixes exercise that branch.

The address guard admitted 81 of 82 training blocks. One 65,112-row
block is below the deliberately conservative page cutoff. The 81 blocks
used 19,484,672 bytes of tape extent with ordinary pages and 14,613,504
with projected pages. C moved 8,211 still-live pages, 3,153,024 bytes,
on crossing. Extent includes page slack. The saving against A/B's full
evacuation is not the saving against W. W already copies a packed suffix.

## Historical controls and caveats

The original 0afb91df full_safe release library suite passed 272 tests,
with six ignored. [Verification](raw/legacy-check.tsv) holds the matching
stock and W results. Five success routes matched complete bytes, SHA-256
and the contiguous fold, including 838,800,784 bytes on Wikidata ×4.
Eleven deliberately invalid streams matched typed errors across sequential,
parallel, reader and guarded placement. An original check that called
every mutation malformed failed even on stock. Flipping onebyte's origin
within the period and truncating text_x8 at a member boundary are both
valid. They are explicitly retained as successes.

The original H source contained unsafe target-feature calls. The archived
pin documents what ran then. In this branch H now forbids unsafe code
and the updated combined overlay was separately compiled through Rust
metadata emission. This carries no timing claim for the revised H.
The previous combined worker already missed its independent guard rule.
The JCC cell for standalone W cannot reverse that decision.
