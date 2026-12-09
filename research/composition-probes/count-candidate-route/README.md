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

## Rescue arm, frozen after run 1 and before any timing of it

Run 1 (`data/run1-blocks.csv`, below) put the cost in building the run index, not in the
search. Following the programme rule *change the lookup before building a faster index*: the
decoder's column path already builds the Ψ table `tt[j] = Ψ(j) << 8 | L[j]` (`bwt::build`, as
libbzip2's fast decoder). Within F bucket c the Ψ values ascend, so the backward-search endpoint
C[c] + rank_c(L, row) is a binary search of that bucket's slice, Ψ is one load, and the
certification reads L[row ± 1] from the low bytes. **Arm table**: the same acquisition and
certification over that table, with no index. `TVector`'s contents are crate-private, so the
probe builds the same table itself (untimed, since the decoder already pays it) and checks per
block that it walks to the shipped walk's bytes, and that the arm's report equals the run-index
arm's exactly. R_T = table / unrle, with the same bands. Scope: this applies where a Ψ table
exists; the run-record path (`src/runs.rs`) builds an LF table instead and walks backward, and
is not priced here.

## Results

Development host: Intel Xeon @ 2.10 GHz (4 vCPUs, cloud container), rustc 1.99.1, `taskset -c 0`,
base master `04e37daf33ad`. Raw per-block rows: [`data/run1-blocks.csv`](data/run1-blocks.csv)
(run-index arms) and [`data/run2-blocks.csv`](data/run2-blocks.csv) (all arms, including table);
digests in [`data/SHA256SUMS`](data/SHA256SUMS); `python3 summarise.py data/run2-blocks.csv`
reproduces the sums. No run was repeated for disturbance; run 2 is the run that times the
rescue arm, and its run-index ratios agree with run 1's to within 5%.

**Exact.** All 431 blocks (209,706,557 encoded rows, 209,700,196 decoded bytes) passed every
check of the contract, in both runs: block CRC, reference walk equal to the shipped walk, count
edges equal to the text-order parse, decoded length predicted before inversion, and (run 2) the
table arm's report identical to the run-index arm's. All 26,927 small cases pass for both arms
(4,394 of the exhaustive words have links).

**Census.** On the 233 blocks with n > 500,000 the Rust route reproduces the C++ census exactly:
12,026 cyclic quartets, 12,026 candidates, no links, 96,205 Ψ moves, 12,026 counts, 11,563
non-unit. Over all 431 blocks: 12,030 cyclic quartets, 12,029 physical candidates (one candidate's context
crosses the physical start and is discarded), 96,230 Ψ moves, 77,374 rank queries, 12,029 counts summing to
5,668, 11,566 non-unit.

**r̂ = r, certified.** `extra_gaps` = 0 on every block: no count of weight other than one sits
inside an L run beside a literal of the same byte, so the weighted column has exactly the r =
15,148,086 runs of L.

**Priced against the shipped RLE1 pass** (corpus sums, run 2; R = arm / unrle):

| arm | ms | R | band |
|---|---:|---:|---|
| shipped `rle::unrle` | 10.32 | 1 | |
| shipped `bwt::walk` (context) | 4,000.4 | | |
| runs from column | 149.38 | | |
| run index | 72.03 | | |
| search over the index | 5.97 | 0.58 | |
| **R1** = index + search | 78.00 | **7.56** | not cheaper |
| **R2** = runs + index + search | 227.38 | **22.03** | not cheaper |
| **R_T** = search over the decoder's Ψ table | 2.45 | **0.237** | cheaper than the pass |

Per block (n > 500,000), medians: unrle 40.4 µs, table arm 8.6 µs (R_T median 0.21, max
1.65; the largest ratios are on blocks with many quartets), index 249 µs, runs from the column
587 µs. A median large block needs 528 Ψ loads and rank probes in all.

## Reading

- The acquisition itself is cheap: about 96 thousand Ψ moves and 77 thousand binary-search
  rank probes for 210 MB. What made the first route expensive was building a run index for it,
  seven times the RLE1 pass, because Wikidata's RLE1 pass is nearly a copy (one count per
  17,000 bytes) and runs at roughly 20 GB/s on this host.
- Asking the table the decoder already has removes that cost entirely: with the Ψ table, the
  counts, their rows and the exact decoded length are known before the walk for under a quarter
  of the RLE1 pass's time, and about 0.06% of the walk's.
- This prices knowledge, not a replacement. The bytes still need expanding; the route can only
  replace discovery inside the pass (finding the four-byte runs) or feed consumers that want the
  length or count rows before inversion (the output-origin and cut work). How much of unrle's
  10.3 ms is discovery rather than copying is not measured here.
- Scope. The Ψ table exists on the column path. The run-record path (`src/runs.rs`) builds an
  LF table and walks backward, so rank there would need a different search; it is not priced.
  The text-order quantity H (maximum prefix expansion) that the output-origin work needed is not
  given by row-order counts alone. Row-coordinate acquisition also assumes a single LF orbit
  (primitive pre-RLE1 block): periodic valid bzip2 blocks such as four zero bytes (`0x00^5` in
  RLE1) split into multiple LF orbits and reject with `CandidateCycle` or expose off-orbit
  candidates, so any production consumer needs an explicit fallback for periodic blocks.
  Development-host ratios only; nothing here is an i9 or production claim.
