# Dictionary line index: registration screen (prototype batch 3)

*Owner direction, 18 December 2026, batch 3 item 2. On paper, nothing built. Neon round 2's R2-C3
(the construction-based route of lane (c); docs/journal/2026-12-18-neon-projected-ideas-round2.md)
is the one lane-(c) idea that neither 18 December screen killed. The owner's test: screen it with
the compute projector against both a full decode and backward search, and register it only if it
beats both on some named query class.*

## Inputs (all returned evidence, nothing new measured)

- Stage instruction counts for one full Open decode of block 85 (n = 900,000), from Cachegrind
  (round 2's hot-path audit table, the same counts the compute projector's validation used):
  Huffman scan 1.37M, `runs::front` 1.78M, construction pass 1 1.71M, endpoint induction 2.69M,
  wiring 0.36M, walk chase 0.86M, spelling and evac 1.86M, RLE1 and CRC 0.84M; 11.55M in all.
- The tape: 0.127 entries per output byte (block 85: m = 101,980 links, 1,575 dictionary words,
  about 56 KiB; research/explorations/projected-ideas/results/tape-census.tsv).
- Backward search at 23243836 (#3690, research/explorations/backward-search/): `\n` is exact on
  every route, 233 hit blocks, **196 certified, 37 not** (results/check-wikidata.tsv). An
  uncertified block is decoded with production's per-block route. The other 198 of Wikidata's 431
  blocks hold no newline, and 197 of them are under 1,000 bytes.

The compute projector's issue model is `t_issue = insns / (IPC × GHz)`. Both routes here read
their inputs sequentially (runs, links, a 56 KiB dictionary that fits L2), and neither has the
walk's dependent L3 chase. So at one IPC the projected ratios equal the instruction ratios. The
chase that the tape route removes is memory-bound at 7-10 i9 workers, so this understates the
tape route's saving there. That is the favourable direction for the idea, which is the right way
to screen.

## Per full block, as a fraction of a decode (11.55M)

| route for an exact newline count | stages | Ir | of a decode |
|---|---|--:|--:|
| full decode | everything | 11.55M | 1.00 |
| tape alone (R2-C3) | scan, front, pass 1, induction, wiring, one pass over `links` (about 0.35M) | 8.26M | 0.72 |
| backward search, certified block | scan, front, the byte's count | 3.15M | 0.27 |
| backward search, uncertified block | the above, then a decode from the scan's symbols | 13.33M | 1.15 |
| backward search with the tape as its exact path for an uncertified block | the above, pass 1 to `links` reusing front's runs | 8.26M | 0.72 |

## Whole Wikidata file, exact line count (233 full blocks, 37 uncertified)

| route | Ir | of a decode | of backward search |
|---|--:|--:|--:|
| full decode | 2,691M | 1.00 | 2.42 |
| tape alone | 1,925M | 0.72 | 1.73 |
| backward search (i4) | 1,111M | 0.41 | 1.00 |
| **backward search + tape for the 37** (front's runs reused) | **923M** | **0.34** | **0.83** |
| backward search + tape for the 37 (front redone) | 989M | 0.37 | 0.89 |

## Verdict: register, for one named class only

- **The class: an exact line count, and line-numbered access built from it.** That means a
  per-block count of `\n`, then decoding only the blocks that hold lines `lo..hi`. On this class
  the composed route projects 0.83-0.89 of backward search and 0.34-0.37 of a decode. That is
  11-17% below backward search, above the 8.5% floor, but only just. It is a hypothesis about a
  property the screen cannot see, not a result.
- **The tape alone loses to backward search** (0.72 against 0.41 of a decode). It is a fallback
  for blocks that backward search cannot certify, not a replacement for backward search.
- **Its value scales with the uncertified fraction f.** Per uncertified block, the tape saves
  about 5.1M of backward search's 10.2M decode (3.3M if front is redone). Against backward
  search's whole route the saving clears 8.5% once f is above about 0.06 (0.11 if front is
  redone). Wikidata's f is 37/233 = 0.16. For a byte that never
  appears as an RLE1 count byte, f = 0 and the tape adds nothing.
- **Dropped at registration: a line-level grep (lines containing a key).**
  - The tape alone has no order. To know which line an occurrence is in, it needs the walk's chase.
  - That is #3661 c3 (killed: it still pays construction, the chase and c2's CRC price) and R2-C1.
    R2-C1 measured 0.899 at one VM thread, and only by waiving the CRC on lines it skipped.
  - Backward search already answers that class at 0.384 (selective, 4 workers). For dense queries
    it costs 1.00-1.07, but beating that needs the bytes spelled for their CRC (c2: 1.87 ns a byte
    on the tape against 0.075).
  - No variant of grep on the tape beats both.
- **The named rival the prototype must beat.** Backward search could certify more blocks itself.
  An exact count of RLE1 count bytes equal to `\n` would need to parse where each RLE1 run is
  aligned; the record lists a tighter rule as its next iteration. If that correction is exact and
  cheaper than pass 1 through `links` on the uncertified blocks, it does the same job for less, and
  this claim is killed. DESIGN.md must price it.

## Blind-spot checks the claim carries

- **Emission order.** A per-block count of `\n` is a sum over one BWT cycle, so order does not
  enter. Line-numbered slices come from blocks that are decoded, in file order, by backward
  search's existing route.
- **Register pressure.** The new hot loop is one table lookup and one add per link. The claim must
  report its stack loads and stores in both builds. The induction code it reuses is production's
  and unchanged (round 2 counted 461 stack loads and 171 stack stores there).
- **Exactness of the changed deliverable.**
  - E1: RLE1. Runs of four or more newlines, and count bytes equal to 0x0A, enter through the
    dictionary's edited length. R2-C3 claimed 431 of 431 blocks exact; that has to be re-checked
    against libbzip2.
  - E2: wrap. None for a single-byte count.
  - E3: seams. None for a count. A line split across two blocks does matter for line-numbered slices.
  - E4: multiple streams, empty blocks and runt blocks. Blocks with no tape (Fallback, not Open)
    take backward search's existing path.
  - CRC: a block answered from the tape is not CRC-checked. It is counted in
    `Stats::crc_unchecked`, as backward search's certified blocks already are, and
    `verify_all` restores identical malformed-input behaviour.
