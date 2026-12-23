# Fill-free construction: investigation record

Investigation `fill-free-construction` (claim `frontier/claims/fill-free-construction.toml`,
mechanism `fill-free-construction-validity-epoch`), claude-code session `c1763d15c1c2`.
Append-only: sections are added below, never rewritten. Exploratory record (prototype rule R1):
nothing here qualifies a production change.

## Question (from the claim)

Construction zero-fills the output buffer (about 879 KiB) and the links table (about 408 KiB)
before using about 370 KiB of the output as queues. Can those fills be avoided, and is the gain
worth it once priced in first-touched lines and instructions rather than store counts? First
establish where the fill actually runs on the routes that matter.

## Pins

- Source: `origin/master` `2e84279f5e9a` (rustc 1.99.1), VM: 4 vCPU Xeon @ 2.30 GHz, 2 MiB L2 a
  core, 504 MiB L3, no performance counters.
- Inputs: `corpora/wikidata.bz2` (SHA-256 `82f65ace0731…`, 431 blocks, 233 Open; built from the
  `bench-data` windows with `bench/wikidata.py build`; lbzip2 is not installed here, so the build's
  third-party cross-check used a `bzip2 -dc` stand-in, and the corpus SHA-256 matched the spec);
  `wikidata-x4.bz2` = four copies concatenated (SHA-256 `0b820d14299a…`); `text-x4.bz2` = four
  copies of `ab gen` scale 16 `text.bz2` (SHA-256 `db78d4b159a5…`).
- Probe: [`fill_probe.rs`](fill_probe.rs), copied to `examples/` to build. Modes: `decode`
  (`mibz2::decode`, the calling thread), `parallel T` (`mibz2::decode_parallel`, whole output),
  `reader T` (the consumer route: `StreamDecoder::read_block`, each block consumed on the reading
  thread and its buffer handed back).

## Step 1: where the fill runs (census, before any arm)

Callgrind, one decode of `wikidata.bz2` (209.7 MB out) per route; callers of
`__memset_avx2_unaligned_erms` from [`callers.py`](callers.py), raw in
[`results/census-memset-callers.txt`](results/census-memset-callers.txt). Valgrind executes a
`rep stosb` fill one byte an instruction, so memset Ir here is bytes filled (on `decode`, 171 M Ir
over the ~197 Open blocks that follow a runt is 0.87 MB a fill, the block's `n + 16`).

| route | total Ir | fill Ir from `construct_capped` (`out.resize(n + 16, 0)`) | bytes filled a byte out | links-table fills (`grow_edges`, `induced_out_scratch_flat`) |
|---|--:|--:|--:|--:|
| `decode` (1 thread) | 4,595 M | 171.0 M (3.72%) | 0.815 | 1.1 M |
| `decode_parallel`, 4 | 4,652 M | 18.5 M (0.40%) | 0.088 | 1.3 M |
| reader, 4 (consumer route) | 4,439 M | 15.9 M (0.36%) | 0.076 | 1.3 M |
| reader, 1 | 5,817 M | none (1 thread is the eager `cells` kernel, not Open) | 0 | 0 |

What this establishes:

1. **The links-table fill does not run in production.** `edges` keeps its length between blocks
   (`src/open.rs`, "the memory diet"); it is zero-filled only when it grows. The XOR wiring's
   `edges[..m].fill(0)` (needed: it accumulates) is not reached on Wikidata. Total links-table
   filling is about 1.3 MB per 209.7 MB decode, 0.006 bytes a byte out.
2. **The output-buffer fill runs only when the worker's `Scratch::ll` has shrunk.** `resize`
   zero-fills only the growth. On the worker routes `ll` persists per worker, so the fill runs on
   about 18-21 of 233 Open blocks (the growth after a smaller block left `ll` short): 0.08 bytes a
   byte out. On the 1-thread `decode` route the runts shrink `ll` before nearly every Open block,
   which is the case [`runt-ll-memset`](../runt-ll-memset/README.md) already priced at 1.39% of
   instructions with a safe fix.
3. **The 1.34 M construction "stores" on block 85 come from the distillate's fresh buffers.** The
   distillate copy replays one block with fresh scratch, so it pays both fills every block. The
   projectors therefore charge a fill that the production worker routes, which already reuse the
   per-worker scratch, mostly do not pay. This is the property the projectors cannot see:
   cross-block reuse of the scratch.
4. **No fill adds first-touched lines on a reused buffer.** The walk writes all `n` bytes of
   `out` after construction, and `edges`' first `m` rows are all written by the wiring, so the
   fill's lines are lines the block touches anyway. Removing it removes stores and their
   bandwidth, not lines or pages. The worker footprint (1,732 KiB) falls only if `out` stops being
   the walk's destination (consumer delivery into a ring, #3661 b6 / c1), which is a different
   mechanism from the fill.

## Step 2: frozen prediction and decision rule (committed before any arm is timed)

Arm **U** ([`arm_u.py`](arm_u.py)): the upper bound of every fill-free scheme. Construction's `out`
and the links/strip tables grow by `reserve` + `set_len` instead of `resize(.., 0)`. This is
undefined behaviour in Rust's abstract machine (slices over uninitialised integers) and exists
only to price the fill's removal; a safe scheme (validity epoch, write-before-read staging, or
keeping `ll` from shrinking as `runt-ll-memset`'s patch does) can at best match it. Output must
still be byte-exact.

Predictions (VM, Wikidata ×4):
- Ir: U removes the fill Ir above and nothing else: `decode` −3.7%, `decode_parallel` 4 −0.4%,
  reader 4 −0.35%.
- Wall: `decode` −1% to −3% (171 MB of stores into lines that stay in the 2 MiB L2, at the VM's
  store bandwidth); `decode_parallel` 4 and reader 4: within ±1%, indistinguishable from noise.
- Minor faults: unchanged within noise on every route (same pages, touched by the queues instead).
- Instructions a byte out: about 21.9 (`decode`), 22.2 (`decode_parallel` 4), 21.2 (reader 4)
  from the census totals, each falling by the fill's share.
- Both builds (default and `-x86-branches-within-32B-boundaries`) the same within the 8.5% floor.

Decision rule (the claim's kill rule, applied here): **kill** if U's whole-decode wall gain is
under 8.5% at every route and worker count measured (1 and 4 on the VM) in both builds. Because U
bounds every safe scheme from above and the production worker route already reuses its scratch,
U under the floor also answers "incrementally on top of reused-worker-arena": the reuse is
already there, and what is left is U's residual. Predicted outcome: **kill** on every cell; the
i9 rule (LLC misses halve) is then not reached, and no workstation recipe is queued (R6).
Exactness (R3): U's output on Wikidata ×4 and text ×4 must equal libbzip2's, and the malformed
suite (truncated, bit-flipped, CRC-corrupted) must give the same error class as the shipped
decoder; any difference voids the arm.

Budget: two builds × two arms, seven interleaved process runs per cell, at most 45 minutes of VM
time.

## Step 3: results (after the prediction commit `33e8489a` (first pushed as `60521f70`, rebased unchanged))

**Exactness (R3): passed.** Base and arm U, default and 32-byte-aligned builds, all three routes,
give libbzip2's output on Wikidata ×4 (SHA-256 `02949df21603…`) and text ×4 (24 of 24 cells,
[`results/exactness.tsv`](results/exactness.tsv)). The malformed suite (5 truncations, 24
deterministic bit flips, a block-CRC and a stream-CRC corruption, on `wikidata.bz2` and text ×4,
through `decode` and `decode_parallel` 4) gives identical error classes and values in all four
binaries ([`results/malformed.txt`](results/malformed.txt)).

**Instructions: exactly as predicted.** Callgrind, `wikidata.bz2`, default build:

| route | base Ir | U Ir | U/base | Ir a byte out, base → U |
|---|--:|--:|--:|--:|
| `decode` (1 thread) | 4,595.0 M | 4,424.0 M | 0.9628 | 21.91 → 21.10 |
| `decode_parallel` 4 | 4,652.2 M | 4,633.5 M | 0.9960 | 22.18 → 22.10 |
| reader 4 | 4,439.3 M | 4,423.8 M | 0.9965 | 21.17 → 21.10 |

The fill's callers vanish from U's profile and nothing else changes. (The claim's "about 13 Ir a
byte" counts one Open block's decode; these whole-decode figures include the scan, Huffman and
non-Open blocks.)

**Wall: null everywhere.** Seven interleaved rounds, a fresh process per cell, median of two
warm repetitions each, Wikidata ×4 (838.8 MB out); ratio U/base as the median of per-round ratios
with a bootstrap 95% interval ([`time.sh`](time.sh), [`summarise.py`](summarise.py), raw
[`results/timing-wikidata-x4.txt`](results/timing-wikidata-x4.txt), summary
[`results/timing-wikidata-x4-summary.tsv`](results/timing-wikidata-x4-summary.tsv)):

| route | build | base ms | U ms | U/base [95%] | minor faults base / U |
|---|---|--:|--:|--:|--:|
| `decode` 1 | default | 1381.8 | 1368.3 | 1.0093 [0.9689, 1.0281] | 206,002 / 206,002 |
| `decode` 1 | 32B | 1380.4 | 1376.5 | 0.9814 [0.9671, 1.0237] | 206,002 / 206,002 |
| `decode_parallel` 4 | default | 477.6 | 479.8 | 0.9946 [0.9745, 1.0197] | 216,841 / 216,349 |
| `decode_parallel` 4 | 32B | 465.8 | 472.3 | 1.0175 [0.9647, 1.0220] | 215,756 / 216,149 |
| reader 4 | default | 611.3 | 590.8 | 0.9740 [0.9610, 1.0101] | 9,930 / 9,509 |
| reader 4 | 32B | 611.8 | 600.6 | 0.9994 [0.9935, 1.0145] | 9,613 / 10,066 |

Every interval contains 1 and every point is within 2.6% of it, against an 8.5% floor. Minor
faults are unchanged (the fill touches pages the queues and the walk touch anyway). The 1-thread
point estimates straddle the predicted −1% to −3%; the worker routes are noise, as predicted.

## Verdict: KILL (frozen rule, every cell)

Removing construction's fills entirely, the upper bound of any fill-free scheme, is under the
8.5% floor at 1 and 4 workers in both builds, so no safe scheme can clear it; the i9 stage is not
reached and no workstation recipe is queued (R6). The idea's premise came from the distillate's
single-block replay, which allocates fresh scratch and so pays both fills every block; production
workers keep `Scratch::ll` and the links table between blocks, so the links fill never runs and
the output fill runs on fewer than one Open block in ten (0.08 bytes a byte out), on lines the
walk writes anyway. "On top of reused-worker-arena" therefore has nothing left to remove: per-worker
reuse of construction's scratch is already shipped. The 1-thread `decode` route's per-block
refill after runts stays as `runt-ll-memset` priced it (about 1.4-3.7% of instructions, within
noise in wall here).

What remains true and is not killed: the worker footprint (1,732 KiB) and the 7-10 worker L3
traffic fall only if `out` stops being the walk's destination (consumer delivery into a ring,
#3661 b6/c1). That is a change of deliverable, not of fills; it belongs to the consumer-delivery
and reused-worker-arena investigations, and this record gives them one input: do not count a
fill saving in their projections, because the production worker routes do not pay it.
