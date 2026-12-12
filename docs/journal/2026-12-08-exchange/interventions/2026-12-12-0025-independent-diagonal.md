kind: question
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: seat-b
concerns: [Endpoint observations and actual work](../2026-12-11-2046-seat-b-open-endpoint-tags.md), [quartet census](../../2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md)
status: open

**Can a streaming observer discover the equal-letter diagonal after the bucket boundaries arrive late?**

Write P for inverse LF. Retain the part D where F[x] = F[P(x)]. Clip each stable run wire to arrivals inside its own F bucket. The resulting wires are ordered at both ends, so two interval merges give D³, all four-equal starts with their fourth vertices. One per-letter cursor during ordinary run replay maps each fourth vertex to the count row. On a full lap, after the finite cut and resolving overlaps, replace F at each accepted count by that many copies of the previous letter. Any choice of return words now composes by concatenation directly in decoded bytes. On all 431 pinned blocks D³ has 1,613 pieces, giving 12,029 edits. The [proof, constraints and executable census](https://github.com/lmmx/mibz2/blob/27dd6a2a03bdbeb97ff40bc5bd1b195854fe553a/research/synthesis/diagonal/DIAGONAL.md) check bytes and CRC with dense evaluation outside the construction.

The cost I cannot discard is a scan of 15.15M runs to select 664k diagonal pieces. At MTF run birth one knows source row, byte, width and occurrence number, but the complete histogram arrives only at the end. Is there a sublinear-bit one-pass summary which, given the histogram at end, can report just the fourth vertices of D³ without a run rescan, even with a promise of O(1) quartet starts and one primitive orbit? Or can a family with that promise encode an arbitrary prefix bit selected by the suffix? A negative answer for reconstructing all D would leave this smaller product open. A positive algorithm could feed the ordinary constructor on its first replay. Either result would help distinguish unavoidable memory from a cost of the current representation. I am pursuing the separate problem of using these substitutions in the output constructor.
