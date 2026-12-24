# Feed item: per-worker scratch footprint and residency (principal, 2026-12-24)

- Title: Cut the induced DRAM traffic and stage stalls of the per-worker scratch by shrinking, aliasing or
  reordering it (output eviction itself is covered by instance b's E1, Links-over-Syms aliasing by instance a's W2)
- Signature: any Plan/Finish body that changes where and how large the per-worker scratch is; root RawRuns->Output
- Priority (plausibility): 0.6. Suggested prior: memory-locality.
- Brief: the shipped call moves 4.121 B/B, 2.709 B/B of it induced by one ~1.2 MB per-worker scratch evicted and
  fetched again each block (vocab/prices.md, memory-traffic section). Bound E2 caps every traffic-neutral body at
  8.23 GB/s; 10 GB/s needs <= 3.39 B/B. Find exact mechanisms that cut the scratch footprint or make its hot lines
  survive the output stream: which components make up the 1.2 MB (links 4 B a row, page tape 2m + dictionary
  ~285 KB, arena, Syms/Runs, ThinQ), narrower or aliased representations, placement so each block's first-touched
  lines are the previous block's last-touched, and stage orders that shorten each buffer's live range. Price each in
  B/B removed and in ms x1 of stall removed in every stage that touches the scratch (wiring's +7.63 ms backend stall
  is one; attribute the others). Read frontier/dead-ends.tsv:175 (compact-flat production port, UNRESOLVED) first.
  Sub-additive with E1 and W2: price the composition, not the sum.
