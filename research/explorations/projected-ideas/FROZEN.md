# Frozen before measurement (explore--projected-ideas)

Written and committed before the measured screen below was run. Projections (run screens) are
not measurements and carry no decision rule beyond the projectors' stated 8.5% resolution.

## c5: counting a pattern by backward search on the BWT string

- **Question.** Can a count-only deliverable (occurrences of a byte pattern in each block) skip
  construction, walk, RLE1 and spelling by backward search on the move-to-front output, at a
  cost well below decoding the block?
- **Contract.** `bwtsearch/` on `corpora/wikidata.bz2` (SHA-256 `82f65ace…`), every block, one
  thread on the 4-vCPU research VM, minimum of 5 repetitions per block and stage. Routes share
  the Huffman scan (reported, not charged to either). Search route = `mtf` + rank bit vectors
  for the patterns' bytes + backward search; decode route = `decode_block` with `OpenCells`
  (which includes `mtf`). Patterns: `"Q5"` with quotes, `enwiki`, `"P31"`, `\n`.
- **Exactness.** Each block's backward-search count is compared with a naive count on the
  decoded block. Differences are allowed only where bzip2's BWT differs from the output: the
  rotation wrap and RLE1 runs; each must be explained or the screen fails.
- **Decision rule.** KEEP if, pooled over blocks, search route ≤ 0.5 × decode route and the
  counts pass the exactness check; KILL if search route > 0.5 × decode route. No reruns to
  change a verdict; one run.
- **Budget.** One run (about 431 × 5 × 2 block passes), under 30 minutes of VM time.
