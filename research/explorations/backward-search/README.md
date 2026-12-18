# Backward search: answering a query from each block's BWT

*Claim `backward-search` (owner direction, 18 December 2026, prototype batch 2). The prototype is
branch `prototype/backward-search`, feature `bwt-search` (off by default), and is not merged: the
branch is the deliverable. [DESIGN.md](DESIGN.md) (`730d07fc`, committed before any code) holds
the mechanism, the exactness argument and the frozen projection. [QUERIES.md](QUERIES.md) names
`text_x4`'s queries; it was committed before any timing on that corpus.*

> **Status, 18 December 2026 (evening): dropped, out of scope.** The owner refocused the
> programme on full-decode throughput; grep-style and changed-deliverable work is out of scope.
> What follows is an exploratory note: the VM result below qualifies nothing. The i9 recipe
> `bench-backward-search-i9` was never queued and will not be run, and its review is cancelled.
> The prototype stays as pushed on `prototype/backward-search` at `232438365a` (draft #3689,
> not merged).

## What it does

`mibz2::search::{count, blocks, lines}` answer a substring query over a whole .bz2. They return
the number of occurrences (overlapping ones included), the blocks holding them, or the matching
lines in file order. `examples/bzgrep.rs` wraps them (`-c`, `-l`, lines by default). Most blocks
are never inverted:

1. Each block is read by the Huffman scan and `runs::front` on a worker. The block magics are
   found by the shipped pooled finder (`pooled::block_magics`), and the chain of blocks is checked
   in order on the calling thread. Anything the chain does not accept hands the rest of the input
   to production's `Scanner`, resumed at exactly that bit.
2. One table of every byte's count every 512 run records supports backward search, LF and Ψ.
3. A **filter** that cannot give a false negative (DESIGN.md, E1) decides whether the block may
   hold an occurrence. If it cannot, its count is exactly 0. If it may, the block is decoded with
   production's per-block route, its CRC checked, and counted.
4. **Certified counts** (count and `-l` only). A candidate whose count from the BWT is proven
   equal to the decoded count is not decoded. The proof is that no occurrence is hidden in or
   split by an RLE1 group and none covers a count byte; the occurrences across the cyclic origin
   are then taken off.
5. **Seams.** Occurrences across block boundaries are found exactly from each block's first output
   bytes (Ψ from `orig_ptr`) and last ones (LF from `orig_ptr`). A block is decoded on the calling
   thread only where its tail is uncertain, because it ends inside an RLE1 group.

## Iterations (VM, 4 vCPUs; Wikidata ×4; 4 workers; ratios against the strongest baseline)

The baseline is the faster of two, at the same worker count and giving the same answer:
- `decode_parallel` plus a memmem pass;
- the shipped in-memory parallel reader (`BzReader::parallel_in_memory`), searched as it lends its
  blocks.

The second takes about 40% less time than the first, and it is the denominator in every cell. The frozen
DESIGN.md projected only the first. Measured against it, every ratio here would be lower.

| iteration | what changed | selective count | absent count | dense count | kept |
|---|---|--:|--:|--:|---|
| i1 `91620f15` | filter, verify by decode, seams by decoding both sides, both scans | 0.548 | 0.453 | 1.023 | superseded |
| i2 | seams' exact bytes from the BWT by LF and Ψ: no seam decode on Wikidata | 0.448 | 0.359 | 1.101 | superseded |
| i3 `3374d6e2` | one 256-way snapshot table every 512 records (the build loop 317M → 82M Ir; an `orig_ptr` test in the record loop removed) | 0.362 | 0.307 | 0.978 | kept for lines |
| i4 `174cda6e` | certified counts | **0.287** | 0.291 | **0.288** | kept |

i1 failed the kill rule (0.548 > 0.5). It was not reported as a result.

## Exactness (E1–E4) and malformed input

- **Wikidata and text.** Count, block list and lines are exact, byte for byte against production's
  per-block decode plus an overlapping memmem. That holds on every route (parallel scan
  certified and uncertified, serial scan, `verify_all`) at 1 and 4 workers, for 9 Wikidata queries
  (including `\n`, where the BWT counts 15,730 but the route returns the true 15,619) and 3 text
  queries ([results/check-wikidata.tsv](results/check-wikidata.tsv),
  [results/check-text.tsv](results/check-text.tsv)).
- **Adversarial fixtures** ([fixtures.py](fixtures.py), [run_fixtures.sh](run_fixtures.sh)): 11
  files and 157 (file, pattern) pairs, each file's output checked against libbzip2. All exact on
  every route ([results/check-fixtures.tsv](results/check-fixtures.tsv)), and again in a debug
  build with its assertions on ([results/check-fixtures-debug.tsv](results/check-fixtures-debug.tsv)),
  including that a certified count equals the decoded one wherever a seam forces a decode.
  A small reference writer takes each block's RLE1 text directly, so the fixtures hold:
  - runs of 1–20, 50 and 250–600 bytes, and patterns of 4, 5, 255, 256, 259 and 260 equal bytes;
  - patterns beginning and ending next to runs (`cy` after `ccccc`);
  - count bytes equal to `\n` and `"`;
  - RLE1 splits libbzip2 never emits: `cccc\x00cccc\x00`, `cccc\x00c`, counts 252–255;
  - occurrences only across a block's cyclic origin;
  - seams, a three-block span through a runt block, and a run across a block boundary;
  - a filtered block whose output ends inside a group (its tail uncertain);
  - empty and one-byte streams, and patterns across streams.
- **Malformed input** ([malformed.py](malformed.py), [results/malformed.tsv](results/malformed.tsv)):
  - **Identical** in kind, block and bit to `decode` on every route: empty input, not bz2,
    truncation (mid-file and at the end), trailing data, an out-of-range `orig_ptr`, a corrupted
    stream end, and any CRC fault in a block the search decodes.
  - **Not identical, by construction.** A block whose symbols are valid but whose output does not
    match its stored CRC is found only by decoding it. Where the filter skips such a block:
    - a payload flip gives **no error**, so the answer is unverified (production gives `BlockCrc`);
    - a flipped stored CRC is caught one level up, as `StreamCrc` at the stream's end.

    `Stats::crc_unchecked` counts the blocks answered without a CRC check, and `bzgrep` says so on
    stderr. `Options::verify_all` restores identical behaviour at a decode's cost. A production
    API must decide whether an unverified answer is acceptable (see the follow-up claim).

## VM results

Wikidata ×4 and text ×4, minima of 5 ABAB-interleaved reps
([results/matrix-i3/](results/matrix-i3/), [results/matrix-i3.tsv](results/matrix-i3.tsv) for
i3; [results/i4/](results/i4/) for i4 count). The decision cell is in bold.

| corpus | build | answer | absent | selective | dense |
|---|---|---|--:|--:|--:|
| Wikidata ×4 | default | count (i4) | 0.291 | **0.287** | 0.288 |
| Wikidata ×4 | 32-byte-aligned | count (i4) | 0.316 | **0.304** | 0.289 |
| Wikidata ×4 | default | lines (i3) | 0.283 | **0.384** | 1.070 |
| Wikidata ×4 | 32-byte-aligned | lines (i3) | 0.286 | **0.391** | 1.001 |
| text ×4 | default | count (i4) | 0.336 | 0.342 | 0.891 |
| text ×4 | 32-byte-aligned | count (i4) | 0.274 | 0.327 | 0.848 |
| text ×4 | default | lines (i3) | 0.343 | 0.448 | 1.074 |
| text ×4 | 32-byte-aligned | lines (i3) | 0.352 | 0.448 | 1.069 |

**1 worker** (i3; [results/matrix-i3.tsv](results/matrix-i3.tsv)): Wikidata selective 0.316
(count) and 0.308 (lines); text selective 0.53–0.56. At 1 worker the serial-scan route is faster
(0.19–0.33), because its scanner adds a second thread: the routes do not have equal thread
budgets there.

**The serial-scan route** at 4 workers is 0.41–0.58. As projected, it is bound by the scan's one
thread. The parallel scan is what clears the rule with margin.

**Kill rule at the VM's full-worker cell:** the selective query on Wikidata ×4 at 4 workers is
0.287 / 0.304 (count, i4) and 0.384 / 0.391 (lines) in the default / 32-byte-aligned builds.
All are under 0.5, so **the VM does not kill**. The i9 decides at 10 workers (below).

**The projection, frozen before code, against the result:**
- selective parallel scan: 0.28–0.38 projected, 0.287–0.391 measured;
- absent: 0.25–0.35 projected, 0.27–0.35 measured;
- serial-scan route: 0.45–0.55 projected, 0.41–0.58 measured;
- lines crossover: 0.6–0.85 projected, 0.89 measured;
- Ir per decoded-equivalent byte: 5.3 projected, 4.64 measured.

The projection did not include certified counts. They remove the count crossover altogether.

## Crossover

The sweep used 14 real Wikidata queries with full-size-block hit fractions from 0 to 0.996, at 4
workers ([results/crossover/summary.tsv](results/crossover/summary.tsv)):

| answer | full decode plus memmem wins past | ratio crosses 0.5 at |
|---|--:|--:|
| lines (hit blocks decoded) | **0.89** | 0.18 |
| count without certification (i3) | 0.91 | 0.15 |
| count and `-l` with certification (i4) | **none**: 0.28–0.35 at every fraction | never |

Any automatic fallback to a full decode should switch on the query's measured candidate-block
fraction (`Stats::candidates`), never on a CPU or corpus name. The prototype has none: past 0.89
the lines answer costs at most 7% more than the baseline.

## Instructions, memory and register pressure

- **Instructions per byte** (one Wikidata copy, 1 worker; [results/ir/ir.tsv](results/ir/ir.tsv),
  per decoded-equivalent byte, which the search never produces, so there is no GB/s figure):
  - selective count: 4.64;
  - dense count (certified): 4.85;
  - selective lines: 5.51;
  - dense lines: 18.13;
  - the shipped streaming reader plus memmem: 20.25 (count) and 21.41 (lines).

  Per compressed byte the same routes are 82, 86, 98, 321, 358 and 379.
- **Memory.** A worker's table is 1 KiB per 512 records (about 120 KiB for a full Wikidata block).
  Count mode keeps only each decoded block's first and last |P| − 1 bytes; lines mode keeps a
  decoded block's bytes until its lines are given out. Nothing is stored beside the .bz2.
- **Spills** ([results/spills.md](results/spills.md)). None in either build. The build loop's
  only stack accesses are the count table's own read-modify-write, one per record; the rank scan
  touches the stack not at all.

## Limits found

- Certification is conservative where RLE1 group boundaries need the parse. Rust indentation of
  36 spaces is coded as `"    "` plus count byte 0x20, so `T'` holds `"    let "` although no
  `l` is a count byte. Only 12 of 52 `text` blocks certify for `let `, and its count stays at
  0.85–0.89. Deciding which of five equal bytes is the count needs the run's alignment; a
  tighter rule is a later iteration.
- Lines need the hit blocks decoded: dense lines cost about what a decode costs.
- A CRC fault in a block the filter skips is not seen (above).

## The i9 run

`.just/backward-search.just` on branch `prototype/backward-search` (`bench-backward-search-i9`,
driven by [i9.py](i9.py)) is the one short i9 recipe that the prototype standard requires once the
VM clears the rule. It covers both builds, 10 and 4 workers, count and lines, three
selectivities, both corpora, seven reps, and the frozen verdict at 10 workers. `expect=15m`.

Not queued: the claim was dropped before the recipe's review (see the status note above). The
only verdict is the VM's, as an exploratory note.

## Reproduce

```sh
git checkout prototype/backward-search
cargo build --release --features bwt-search --examples
CARGO_TARGET_DIR=target/jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' \
  cargo build --release --features bwt-search --examples
# corpora: bench/wikidata.py build ... corpora/wikidata.bz2 (SHA-256 82f65ace…);
#          examples/ab gen DIR 16 -> text.bz2 (2329ab0e…); each concatenated four times
d=research/explorations/backward-search
python3 $d/fixtures.py FX && $d/run_fixtures.sh target/release/examples/bwt_search_bench FX
target/release/examples/bwt_search_bench check corpora/wikidata.bz2 Berlin '"P31"' ...
python3 $d/malformed.py target/release/examples/bwt_search_bench corpora/wikidata.bz2 MAL
$d/matrix.sh 5 $d/results/matrix-i3        # (i3 binaries)
ARMS=baseline,stream,parallel,nocert target/release/examples/bwt_search_bench time corpora/wikidata-x4.bz2 5 4 count 'Douglas Adams' Berlin '"P31"'
target/release/examples/bzgrep -c Berlin corpora/wikidata-x4.bz2
```
