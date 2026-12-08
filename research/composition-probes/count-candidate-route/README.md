# The count-candidate route in Rust (T7)

Investigation `decoder-composition--count-candidate-route`, taken from journal swarm task T7
([routing and spelling, 8 December](../../../docs/journal/2026-12-08-routing-and-spelling/README.md#tasks-for-the-swarm-not-for-the-steering-chats)),
run 20261208T181813Z-ab99f2.

## Question

Can a decoder know every RLE1 count of a block, as (L row of the count byte, value), before
inverting the BWT, and what does that cost against the shipped RLE1 pass? Are the resulting
weighted labels run-constant, so the weighted column keeps exactly the r runs of L (r̂ = r)?

Closest prior attempts, and what changes here:
- [Choosing the output origin after RLE1](../../../docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md)
  proved the same row-order recovery (three backward extensions, four FL steps, links, greedy
  chains) and checked it in C++ on Wikidata x1, pricing it in run-record bytes and query counts,
  not time.
- The [sparse-count bundle](../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/sparse_counts/README.md)
  (C++, 233 blocks with n > 500,000) found 12,026 counts, no links, 96,205 Ψ moves and zero
  extra weighted boundaries, with one development-host index and search time per block, never
  set against the decoder's own RLE1 pass.
- Here: Rust, on the shipped stage outputs (`mtf::mtf`'s column, `orig_ptr`), exact against the
  shipped walk and unrle on **every** block, and timed beside the shipped `rle::unrle` and
  `bwt::walk` on the same block in the same process.

## Contract (frozen before any timing)

- Input: the 12 Wikidata windows (`bench-data`, `windows/wikidata-20261019`), streams rebuilt by
  `examples/windows.rs`, concatenated; SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`
  (equal to the manifest's `corpus_sha256`).
- Exactness, per block, before timing: block CRC of the shipped walk+unrle; the reference walk
  over the run index reproduces the shipped walk's bytes; the acquired count edges equal the
  reference walk's text-order RLE1 parse (row and value of every count); the predicted decoded
  length n − counts + Σ values equals the shipped unrle output length. Any failure aborts.
- Small cases (`tests/small.rs`): every primitive word on two symbols through length 13 and three
  through length 8, plus 1,000 seeded long-run words (26,927 cases, as the C++ test).
- Arms, each the minimum of 7 repetitions on the thread CPU clock, single thread
  (`taskset -c 0`), warm: **unrle** (shipped `rle::unrle`, detected kernels, output reserved),
  **walk** (shipped `bwt::walk`, context only), **runs** (maximal runs from the column, scalar),
  **index** (F-ordered run index from the runs), **search** (acquisition and certification).
- Decision rule, on corpus sums over all blocks:
  - R1 = (index + search) / unrle prices the route where run records already exist (the MTF stage
    produces runs; `src/runs.rs` already builds records from symbols). R1 < 0.10 reads as
    *negligible beside the pass*; 0.10 ≤ R1 < 1 as *cheaper than the pass*; otherwise *not cheaper*.
  - R2 = (runs + index + search) / unrle prices it from the column alone, with the same bands.
  - r̂ = r is certified on this corpus iff `extra_gaps` = 0 on every block.
- Budget: one development-host run of the whole corpus, one repetition of that run if the first
  is disturbed (stated if used). The development host is not the i9; ratios, not absolute times,
  carry the verdict, and no production or i9 claim follows from it.
