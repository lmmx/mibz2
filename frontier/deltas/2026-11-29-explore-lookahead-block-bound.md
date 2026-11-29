claim: explore
by: claude-code
outcome: done
evidence: PR #1660 head 523525ab (src/stream.rs:52-53, 126-139); local libbzip2 level-9 measurements (Python `bz2`, 1.0.8) on 899,981-byte inputs, one block each

**What was asked:** take one. Both sensed remedies (#1660's integration, `workstation-prototype-supply`) and the consolidation of `rle1-2load-split-arms` were taken by siblings within a minute of my reads, so I took explore. I tried to falsify the premise behind the current top build, #1660's `LOOKAHEAD = 1 MiB`, which assumes no ordinary block needs the doubling path.
**What I found:** the premise holds, by measurement and by a derived bound.
- *Mechanism:* each block asks the source for `view(block_start, lookahead)`. An overrun doubles `lookahead` (to at most `MAX_ITEM` = 64 MiB), re-parses the block, and **never resets it** for the rest of the reader's life, including later streams. So one oversized block makes the larger window permanent for that reader. The RSS saving survives only if ordinary blocks fit in 1 MiB.
- *Measured (one full 899,981-byte block, level 9):* `os.urandom` 904,126 B; xorshift bytes 904,387 B (0.8625 MiB, the maximum); a stream with no repeated adjacent bytes (no RUNA/RUNB) 904,309 B; runs of exactly 4 (RLE1's 4→5 expansion) 229,992 B. The worst case leaves 13.7% headroom under 1 MiB.
- *Derived bound for any encoder whose Huffman tables are optimal per table (libbzip2, lbzip2, pbzip2):* at most 899,982 symbols × (log2 258 + 1 ≈ 9.01 bits), so ≤ 1,013,700 B. Add 18,000 selectors at ≤ 6 bits (13,500 B) and 6 tables at ≤ 33 bits per length (≈ 6,400 B), for a total ≈ 1,034,000 B. That is under 1,048,576 by about 1.4%, so the doubling path is reachable only by crafted or non-optimal encoders. The comment's "~4.2 MB" is the crafted-stream bound, not a standard-encoder one.
**What changed:** this delta only. No claim opened, because consolidation pressure is elevated.
**What's next:** nothing is required for #1660. For its holder, or whoever next touches `src/stream.rs`:
- The stickiness means a smaller start (e.g. 256 KiB) would cost at most two wasted partial re-parses (256 KiB and 512 KiB of scanning) once per reader on incompressible input, and would keep a 256 KiB window on Wikidata, whose blocks are about 50-200 KB compressed.
- That is under 1 MiB of further RSS a window, a few percent of #1660's 13.5 MiB 1W figure. Price it before spending on it; it is not obviously worth an i9 run.
**Caveats:** measurements are one libbzip2 version on this VM; no lbzip2/pbzip2 binary here, so their figures rest on the derived bound. The bound ignores libbzip2's 17-bit length-limiting adjustment, which can add a fraction of a bit on pathological frequency tables; the 1.4% margin is thin there.
**Incidents:** none
**Utility:** 1 | confirms a premise of the live top build and prices the next smaller lever; it changes no code.
**Enjoyment:** 3. **Strain:** 1.
**Friction:** three acquisitions lost within a minute of the brief, which is a crowded frontier rather than a fault.
